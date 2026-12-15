//! Trains CFR-7's strategy by self-play on the simplified heads-up game in `bots::cfr`.
//!
//! Monte Carlo CFR with external sampling: each iteration deals one hand, then for each
//! player in turn walks the game tree, trying every move at that player's decisions and
//! one sampled move at the opponent's. Regret for not having played a move builds up,
//! and the next strategy plays moves in proportion to their positive regret. The
//! *average* strategy over all iterations is what's saved. Iterations run in parallel
//! batches against a frozen copy of the regrets, and older batches count for less
//! (linear CFR).
//!
//! ```text
//! cargo run --release -p trainer -- --iterations 2000000
//! ```
//!
//! writes `crates/bots/data/cfr7.strategy`, which CFR-7 builds in.

use std::collections::HashMap;
use std::thread;
use std::time::Instant;

use bots::cfr::{self, Outcome, Round, Strategy, MOVES};
use engine::card::Card;
use engine::deck::Deck;
use engine::evaluator::evaluate_best;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

/// The game trained: 50/100 blinds, 10,000 chips each (100 big blinds), as the duel.
const SMALL: u64 = 50;
const BIG: u64 = 100;
const STACK: u64 = 10_000;

struct Settings {
    iterations: u64,
    threads: usize,
    batch: u64,
    samples: u32,
    seed: u64,
    out: String,
}

impl Settings {
    fn from_args() -> Settings {
        let mut settings = Settings {
            iterations: 1_000_000,
            threads: thread::available_parallelism().map_or(4, |n| n.get()),
            batch: 2_000,
            samples: 48,
            seed: 7,
            out: "crates/bots/data/cfr7.strategy".to_string(),
        };
        let args: Vec<String> = std::env::args().skip(1).collect();
        for pair in args.chunks(2) {
            let value = pair.get(1).expect("each option needs a value");
            match pair[0].as_str() {
                "--iterations" => settings.iterations = value.parse().unwrap(),
                "--threads" => settings.threads = value.parse().unwrap(),
                "--batch" => settings.batch = value.parse().unwrap(),
                "--samples" => settings.samples = value.parse().unwrap(),
                "--seed" => settings.seed = value.parse().unwrap(),
                "--out" => settings.out = value.clone(),
                other => panic!("unknown option {other}"),
            }
        }
        settings
    }
}

/// What's learned at one decision: regret for each move, and the running sum of the
/// strategy played (whose average is the answer).
#[derive(Clone, Copy, Default)]
struct Node {
    regret: [f64; MOVES],
    sum: [f64; MOVES],
}

type Table = HashMap<u64, Node>;

/// Plays moves in proportion to positive regret; evenly if none is positive.
fn current_strategy(table: &Table, key: u64, legal: [bool; MOVES]) -> [f64; MOVES] {
    let regret = table.get(&key).map_or([0.0; MOVES], |n| n.regret);
    let mut strategy = [0.0; MOVES];
    let mut total = 0.0;
    for mv in 0..MOVES {
        if legal[mv] && regret[mv] > 0.0 {
            strategy[mv] = regret[mv];
            total += regret[mv];
        }
    }
    if total > 0.0 {
        strategy.iter_mut().for_each(|p| *p /= total);
    } else {
        let count = legal.iter().filter(|&&l| l).count() as f64;
        for mv in 0..MOVES {
            strategy[mv] = if legal[mv] { 1.0 / count } else { 0.0 };
        }
    }
    strategy
}

/// One dealt hand: each player's hand group per street and who wins at showdown.
struct Deal {
    groups: [[u8; 4]; 2],
    /// +1 if player 0 wins at showdown, -1 if player 1 does, 0 for a split.
    showdown: i8,
}

impl Deal {
    fn new(rng: &mut StdRng, samples: u32) -> Deal {
        let mut deck: Vec<Card> = Deck::new().cards;
        let (cards, _) = deck.partial_shuffle(rng, 9);
        let holes = [[cards[0], cards[1]], [cards[2], cards[3]]];
        let board = &cards[4..9];
        let mut groups = [[0u8; 4]; 2];
        for p in 0..2 {
            groups[p][0] = cfr::preflop_class(holes[p]);
            for (street, shown) in [(1, 3), (2, 4), (3, 5)] {
                groups[p][street] = cfr::postflop_bucket(holes[p], &board[..shown], samples, rng);
            }
        }
        let value = |hole: [Card; 2]| {
            let mut seven = [hole[0]; 7];
            seven[..2].copy_from_slice(&hole);
            seven[2..].copy_from_slice(board);
            evaluate_best(&seven)
        };
        let showdown = match value(holes[0]).cmp(&value(holes[1])) {
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less => -1,
        };
        Deal { groups, showdown }
    }
}

/// Where a hand stands: the street, its betting round, chips put in on earlier streets,
/// the stack-to-pot group this street started with, and who raised last street.
#[derive(Clone)]
struct State {
    street: u8,
    round: Round,
    earlier: [u64; 2],
    spr: u8,
    raised_last: [bool; 2],
}

impl State {
    fn start() -> State {
        State {
            street: 0,
            round: Round::preflop(SMALL, BIG, STACK),
            earlier: [0, 0],
            spr: 0,
            raised_last: [false, false],
        }
    }

    fn key(&self, deal: &Deal) -> u64 {
        let p = self.round.to_act;
        cfr::key(
            self.street,
            p == 0,
            deal.groups[p][self.street as usize],
            self.spr,
            self.raised_last[p],
            &self.round.history,
        )
        .expect("the raise cap keeps move lists short")
    }

    /// Total chips player `p` has put in this hand.
    fn put_in(&self, p: usize) -> u64 {
        self.earlier[p] + self.round.bets[p]
    }

    /// Plays `mv`. Returns the next state, or the result for `traverser` in big blinds
    /// if the hand is over.
    fn play(&self, mv: usize, deal: &Deal, traverser: usize) -> Result<State, f64> {
        let mover = self.round.to_act;
        let mut next = self.clone();
        match next.round.apply(mv) {
            Outcome::Continue => Ok(next),
            Outcome::Folded => {
                let lost = next.put_in(mover) as f64 / BIG as f64;
                Err(if mover == traverser { -lost } else { lost })
            }
            Outcome::Closed => {
                let all_in = next.round.stacks.contains(&0);
                if next.street == 3 || all_in {
                    let other = 1 - traverser;
                    let sign = if traverser == 0 {
                        deal.showdown
                    } else {
                        -deal.showdown
                    };
                    let at_stake = next.put_in(other).min(next.put_in(traverser)) as f64;
                    return Err(sign as f64 * at_stake / BIG as f64);
                }
                // Next street: who made the last raise of this one?
                let first = if next.street == 0 { 0 } else { 1 };
                let last_raiser = next
                    .round
                    .history
                    .iter()
                    .rposition(|&m| m as usize >= cfr::HALF_POT)
                    .map(|i| (first + i) % 2);
                let earlier = [next.put_in(0), next.put_in(1)];
                let pot = next.round.total_pot();
                let stacks = next.round.stacks;
                Ok(State {
                    street: next.street + 1,
                    round: Round::postflop(pot, stacks, BIG),
                    earlier,
                    spr: cfr::spr_class(pot, stacks[0].min(stacks[1])),
                    raised_last: [last_raiser == Some(0), last_raiser == Some(1)],
                })
            }
        }
    }
}

/// One walk of the tree for `traverser`, reading regrets from `frozen` and adding the
/// changes to `delta`. Returns the traverser's expected result in big blinds.
fn traverse(
    state: &State,
    deal: &Deal,
    traverser: usize,
    weight: f64,
    frozen: &Table,
    delta: &mut Table,
    rng: &mut StdRng,
) -> f64 {
    let key = state.key(deal);
    let legal = state.round.legal();
    let strategy = current_strategy(frozen, key, legal);
    let value_of =
        |mv: usize, delta: &mut Table, rng: &mut StdRng| match state.play(mv, deal, traverser) {
            Ok(next) => traverse(&next, deal, traverser, weight, frozen, delta, rng),
            Err(result) => result,
        };

    if state.round.to_act == traverser {
        // Try every move; regret is how much better each did than the mix.
        let mut values = [0.0; MOVES];
        let mut expected = 0.0;
        for mv in (0..MOVES).filter(|&mv| legal[mv]) {
            values[mv] = value_of(mv, delta, rng);
            expected += strategy[mv] * values[mv];
        }
        let node = delta.entry(key).or_default();
        for mv in (0..MOVES).filter(|&mv| legal[mv]) {
            node.regret[mv] += values[mv] - expected;
        }
        expected
    } else {
        // The opponent: record the strategy played, then sample one move.
        let node = delta.entry(key).or_default();
        for (sum, played) in node.sum.iter_mut().zip(strategy) {
            *sum += weight * played;
        }
        let mut spin: f64 = rng.gen();
        let mut chosen = (0..MOVES).rev().find(|&mv| legal[mv]).unwrap();
        for mv in (0..MOVES).filter(|&mv| legal[mv]) {
            if spin < strategy[mv] {
                chosen = mv;
                break;
            }
            spin -= strategy[mv];
        }
        value_of(chosen, delta, rng)
    }
}

/// The average strategy, as chances out of 255. Moves played less than 3% of the time
/// are dropped (they're mostly noise from early iterations).
fn average_strategy(table: &Table) -> Strategy {
    let mut strategy = Strategy::default();
    for (&key, node) in table {
        let total: f64 = node.sum.iter().sum();
        if total <= 0.0 {
            continue;
        }
        let mut chances = node.sum.map(|s| s / total);
        chances.iter_mut().for_each(|c| {
            if *c < 0.03 {
                *c = 0.0
            }
        });
        let kept: f64 = chances.iter().sum();
        let bytes = chances.map(|c| (c / kept * 255.0).round() as u8);
        if bytes.iter().any(|&b| b > 0) {
            strategy.table.insert(key, bytes);
        }
    }
    strategy
}

fn main() {
    let settings = Settings::from_args();
    let batches = settings
        .iterations
        .div_ceil(settings.batch * settings.threads as u64);
    println!(
        "training {} iterations: {} batches of {} on {} threads, {} samples per hand group",
        settings.iterations, batches, settings.batch, settings.threads, settings.samples
    );

    let started = Instant::now();
    let mut table = Table::new();
    for batch in 1..=batches {
        let frozen = &table;
        let deltas: Vec<Table> = thread::scope(|scope| {
            let workers: Vec<_> = (0..settings.threads)
                .map(|worker| {
                    let seed = settings.seed ^ (batch << 16) ^ worker as u64;
                    scope.spawn(move || {
                        let mut rng = StdRng::seed_from_u64(seed);
                        let mut delta = Table::new();
                        for _ in 0..settings.batch {
                            let deal = Deal::new(&mut rng, settings.samples);
                            for traverser in 0..2 {
                                let start = State::start();
                                traverse(
                                    &start,
                                    &deal,
                                    traverser,
                                    batch as f64,
                                    frozen,
                                    &mut delta,
                                    &mut rng,
                                );
                            }
                        }
                        delta
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().unwrap()).collect()
        });

        // Linear CFR: everything so far counts batch / (batch + 1) as much as the new batch.
        let discount = batch as f64 / (batch as f64 + 1.0);
        for node in table.values_mut() {
            node.regret.iter_mut().for_each(|r| *r *= discount);
            node.sum.iter_mut().for_each(|s| *s *= discount);
        }
        for delta in deltas {
            for (key, change) in delta {
                let node = table.entry(key).or_default();
                for mv in 0..MOVES {
                    node.regret[mv] += change.regret[mv];
                    node.sum[mv] += change.sum[mv];
                }
            }
        }

        if batch % 10 == 0 || batch == batches {
            let done = batch * settings.batch * settings.threads as u64;
            let seconds = started.elapsed().as_secs_f64();
            println!(
                "batch {batch}/{batches}: {done} iterations, {} decisions, {:.0} s ({:.0}/s)",
                table.len(),
                seconds,
                done as f64 / seconds
            );
        }
    }

    let strategy = average_strategy(&table);
    std::fs::write(&settings.out, strategy.to_bytes()).expect("write the strategy file");
    println!(
        "wrote {} decisions to {} in {:.0} s",
        strategy.table.len(),
        settings.out,
        started.elapsed().as_secs_f64()
    );
}
