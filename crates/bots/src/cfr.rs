//! The simplified ("abstracted") heads-up game that CFR-7's strategy is trained on, shared
//! by the trainer (`crates/trainer`) and the bot so both use exactly the same rules.
//!
//! - **Moves:** five per turn: fold, check or call, bet or raise half the pot, the pot,
//!   or all-in. At most [`RAISE_CAP`] sized raises per street (all-in stays allowed).
//! - **Hands:** before the flop, the 169 starting hands ([`preflop_class`]); after it,
//!   [`BUCKETS`] groups by the share of the pot the hand wins against one random hand
//!   ([`postflop_bucket`]).
//! - **What a decision depends on ([`key`]):** street, position, hand group, stack-to-pot
//!   ratio at the start of the street, whether this player made the last raise on the
//!   previous street, and the moves so far this street. Earlier streets' moves are
//!   forgotten, so a real hand that reached heads-up any way can be looked up.
//! - **Strategy file:** `data/cfr7.strategy`, written by the trainer and built into the
//!   bot: for each key, the chance of each move out of 255.

use std::collections::HashMap;
use std::sync::OnceLock;

use engine::card::Card;
use engine::deck::Deck;
use engine::evaluator::evaluate_best;
use rand::seq::SliceRandom;
use rand::Rng;

/// Moves in the simplified game, by index.
pub const FOLD: usize = 0;
pub const CALL: usize = 1;
pub const HALF_POT: usize = 2;
pub const POT: usize = 3;
pub const ALL_IN: usize = 4;
pub const MOVES: usize = 5;
/// Names for notes and logs.
pub const MOVE_NAMES: [&str; MOVES] = ["fold", "call", "half pot", "pot", "all-in"];

/// Sized raises (half pot, pot) allowed per street; all-in is always allowed.
pub const RAISE_CAP: u8 = 4;
/// Hand groups after the flop.
pub const BUCKETS: u8 = 10;
/// Longest move list per street that a key can hold.
const MAX_HISTORY: usize = 12;

/// One betting round between two players. Player 0 is the button: it acts first before
/// the flop and last after it. Chip counts are this street's only; `pot` holds
/// everything from earlier streets.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub pot: u64,
    pub bets: [u64; 2],
    /// Chips each player has behind (not yet bet).
    pub stacks: [u64; 2],
    pub to_act: usize,
    pub raises: u8,
    /// Smallest legal raise increment (the last raise's size, at least a big blind).
    pub min_raise: u64,
    pub acted: [bool; 2],
    /// Moves made this street, in order.
    pub history: Vec<u8>,
}

/// What a move did to the round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// The next player acts.
    Continue,
    /// The player who moved folded.
    Folded,
    /// Bets are level: the street is over.
    Closed,
}

impl Round {
    /// Preflop: blinds posted, the button (small blind) to act. `stack` is each
    /// player's stack before the blinds (the effective stack).
    pub fn preflop(small: u64, big: u64, stack: u64) -> Round {
        Round {
            pot: 0,
            bets: [small.min(stack), big.min(stack)],
            stacks: [stack.saturating_sub(small), stack.saturating_sub(big)],
            to_act: 0,
            raises: 0,
            min_raise: big,
            acted: [false, false],
            history: Vec::new(),
        }
    }

    /// A street after the flop: the big blind (player 1) acts first.
    pub fn postflop(pot: u64, stacks: [u64; 2], big: u64) -> Round {
        Round {
            pot,
            bets: [0, 0],
            stacks,
            to_act: 1,
            raises: 0,
            min_raise: big,
            acted: [false, false],
            history: Vec::new(),
        }
    }

    pub fn current_bet(&self) -> u64 {
        self.bets[0].max(self.bets[1])
    }

    pub fn to_call(&self) -> u64 {
        (self.current_bet() - self.bets[self.to_act]).min(self.stacks[self.to_act])
    }

    /// Everything in the middle, this street included.
    pub fn total_pot(&self) -> u64 {
        self.pot + self.bets[0] + self.bets[1]
    }

    /// The total bet this street that `mv` raises to, or `None` if it isn't a raise
    /// that's allowed here. Sized raises that come out at all-in or more are left to
    /// [`ALL_IN`], and a half-pot raise the same as the pot raise is dropped.
    pub fn raise_to(&self, mv: usize) -> Option<u64> {
        let p = self.to_act;
        let all_in = self.bets[p] + self.stacks[p];
        let opponent_can_act = self.stacks[1 - p] > 0;
        if all_in <= self.current_bet() || !opponent_can_act {
            return None; // can only call
        }
        match mv {
            ALL_IN => Some(all_in),
            HALF_POT | POT => {
                if self.raises >= RAISE_CAP {
                    return None;
                }
                let sized = |fraction: f64| {
                    let after_call = (self.total_pot() + self.to_call()) as f64;
                    let to = self.current_bet() + (after_call * fraction).round() as u64;
                    to.max(self.current_bet() + self.min_raise)
                };
                let to = if mv == HALF_POT {
                    sized(0.5)
                } else {
                    sized(1.0)
                };
                if to >= all_in || (mv == HALF_POT && to == sized(1.0)) {
                    None
                } else {
                    Some(to)
                }
            }
            _ => None,
        }
    }

    /// Which of the five moves are allowed.
    pub fn legal(&self) -> [bool; MOVES] {
        let mut legal = [false; MOVES];
        legal[FOLD] = self.to_call() > 0;
        legal[CALL] = true;
        for mv in [HALF_POT, POT, ALL_IN] {
            legal[mv] = self.raise_to(mv).is_some();
        }
        legal
    }

    /// Plays a move, which must be legal.
    pub fn apply(&mut self, mv: usize) -> Outcome {
        let p = self.to_act;
        self.history.push(mv as u8);
        match mv {
            FOLD => return Outcome::Folded,
            CALL => {
                let paid = self.to_call();
                self.bets[p] += paid;
                self.stacks[p] -= paid;
                self.acted[p] = true;
            }
            _ => {
                let to = self.raise_to(mv).expect("move must be legal");
                let increment = to - self.current_bet();
                if mv != ALL_IN {
                    self.raises += 1;
                }
                self.min_raise = self.min_raise.max(increment);
                self.stacks[p] -= to - self.bets[p];
                self.bets[p] = to;
                self.acted = [false, false];
                self.acted[p] = true;
            }
        }
        let level = self.bets[0] == self.bets[1];
        let someone_all_in_and_called =
            (self.stacks[0] == 0 || self.stacks[1] == 0) && self.to_call_for(1 - p) == 0;
        if (self.acted[0] && self.acted[1] && level) || someone_all_in_and_called {
            return Outcome::Closed;
        }
        self.to_act = 1 - p;
        Outcome::Continue
    }

    fn to_call_for(&self, p: usize) -> u64 {
        (self.current_bet() - self.bets[p]).min(self.stacks[p])
    }

    /// The simplified move closest to a real one: a raise to `to` chips (this street's
    /// total) is matched to the allowed raise nearest in size (compared as ratios), and
    /// anything else to fold or call.
    pub fn nearest(&self, to: Option<u64>) -> usize {
        let Some(to) = to else {
            return CALL;
        };
        let legal = self.legal();
        let mut best = CALL;
        let mut best_gap = f64::INFINITY;
        for mv in [HALF_POT, POT, ALL_IN] {
            if let (true, Some(size)) = (legal[mv], self.raise_to(mv)) {
                let gap = (to.max(1) as f64 / size as f64).ln().abs();
                if gap < best_gap {
                    best = mv;
                    best_gap = gap;
                }
            }
        }
        best
    }
}

/// Stack-to-pot ratio group at the start of a street (0 = very deep, 3 = nearly
/// all-in): decides how much a hand can win or lose.
pub fn spr_class(pot: u64, effective_stack: u64) -> u8 {
    let spr = effective_stack as f64 / pot.max(1) as f64;
    match spr {
        s if s > 8.0 => 0,
        s if s > 3.0 => 1,
        s if s > 1.0 => 2,
        _ => 3,
    }
}

/// The 169 starting hands as 0..169: pairs 0-12, suited 13-90, offsuit 91-168.
pub fn preflop_class(hole: [Card; 2]) -> u8 {
    let (a, b) = (hole[0].rank.get_rank(), hole[1].rank.get_rank());
    let (hi, lo) = (a.max(b), a.min(b));
    if hi == lo {
        return hi - 2;
    }
    let pair_of_ranks = (hi - 2) * (hi - 3) / 2 + (lo - 2); // 0..78
    if hole[0].suit == hole[1].suit {
        13 + pair_of_ranks
    } else {
        91 + pair_of_ranks
    }
}

/// Share of the pot `hole` wins against one random hand, the rest of the board dealt at
/// random, by `samples` deals.
pub fn equity_vs_one(hole: [Card; 2], board: &[Card], samples: u32, rng: &mut impl Rng) -> f64 {
    let mut deck: Vec<Card> = Deck::new()
        .cards
        .into_iter()
        .filter(|c| !hole.contains(c) && !board.contains(c))
        .collect();
    let needed = 2 + 5 - board.len();
    let mut won = 0.0;
    let mut mine = [hole[0]; 7];
    let mut theirs = [hole[0]; 7];
    for _ in 0..samples {
        let (dealt, _) = deck.partial_shuffle(rng, needed);
        let full_board: Vec<Card> = board.iter().chain(&dealt[2..]).copied().collect();
        mine[..2].copy_from_slice(&hole);
        mine[2..].copy_from_slice(&full_board);
        theirs[..2].copy_from_slice(&dealt[..2]);
        theirs[2..].copy_from_slice(&full_board);
        let (me, them) = (evaluate_best(&mine), evaluate_best(&theirs));
        won += match me.cmp(&them) {
            std::cmp::Ordering::Greater => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Less => 0.0,
        };
    }
    won / samples as f64
}

/// Hand group after the flop, 0 (worst) to `BUCKETS - 1`, by equity against one random hand.
pub fn postflop_bucket(hole: [Card; 2], board: &[Card], samples: u32, rng: &mut impl Rng) -> u8 {
    let equity = equity_vs_one(hole, board, samples, rng);
    ((equity * BUCKETS as f64) as u8).min(BUCKETS - 1)
}

/// What a decision depends on, packed into one number. `street` is 0 (preflop) to 3
/// (river); `hand` is the [`preflop_class`] before the flop and the [`postflop_bucket`]
/// after; `spr` and `raised_last` are ignored before the flop. `None` if this street's
/// move list is too long to hold.
pub fn key(
    street: u8,
    button: bool,
    hand: u8,
    spr: u8,
    raised_last: bool,
    history: &[u8],
) -> Option<u64> {
    if history.len() > MAX_HISTORY {
        return None;
    }
    let (spr, raised_last) = if street == 0 {
        (0, false)
    } else {
        (spr, raised_last)
    };
    let mut k = street as u64;
    k = k << 1 | button as u64;
    k = k << 8 | hand as u64;
    k = k << 2 | spr as u64;
    k = k << 1 | raised_last as u64;
    k = k << 4 | history.len() as u64;
    for &mv in history {
        k = k << 3 | mv as u64;
    }
    Some(k)
}

/// A trained strategy: for each [`key`], the chance of each move out of 255.
#[derive(Default)]
pub struct Strategy {
    pub table: HashMap<u64, [u8; MOVES]>,
}

impl Strategy {
    /// Reads the file format: per entry, the key (8 bytes, little-endian) then five chances.
    pub fn from_bytes(bytes: &[u8]) -> Strategy {
        let (entries, _) = bytes.as_chunks::<{ 8 + MOVES }>();
        let table = entries
            .iter()
            .map(|chunk| {
                let key = u64::from_le_bytes(chunk[..8].try_into().unwrap());
                let mut chances = [0u8; MOVES];
                chances.copy_from_slice(&chunk[8..]);
                (key, chances)
            })
            .collect();
        Strategy { table }
    }

    /// Writes entries sorted by key, so the same training gives the same file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut keys: Vec<&u64> = self.table.keys().collect();
        keys.sort();
        let mut out = Vec::with_capacity(keys.len() * (8 + MOVES));
        for key in keys {
            out.extend_from_slice(&key.to_le_bytes());
            out.extend_from_slice(&self.table[key]);
        }
        out
    }

    /// Picks a move for `key` among the `legal` ones, or `None` if the key wasn't trained.
    pub fn choose(&self, key: u64, legal: [bool; MOVES], rng: &mut impl Rng) -> Option<usize> {
        let chances = self.table.get(&key)?;
        let weights: Vec<u32> = (0..MOVES)
            .map(|mv| if legal[mv] { chances[mv] as u32 } else { 0 })
            .collect();
        let total: u32 = weights.iter().sum();
        if total == 0 {
            return None;
        }
        let mut spin = rng.gen_range(0..total);
        for (mv, &weight) in weights.iter().enumerate() {
            if spin < weight {
                return Some(mv);
            }
            spin -= weight;
        }
        None
    }

    /// The strategy built into the bot (empty until the trainer has written one).
    pub fn built_in() -> &'static Strategy {
        static STRATEGY: OnceLock<Strategy> = OnceLock::new();
        STRATEGY.get_or_init(|| Strategy::from_bytes(include_bytes!("../data/cfr7.strategy")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(text: &str) -> Vec<Card> {
        text.split_whitespace()
            .map(|c| c.parse().unwrap())
            .collect()
    }

    #[test]
    fn preflop_classes_cover_169_hands() {
        let deck = Deck::new().cards;
        let mut seen = std::collections::HashSet::new();
        for (i, &a) in deck.iter().enumerate() {
            for &b in &deck[i + 1..] {
                let class = preflop_class([a, b]);
                assert!(class < 169);
                seen.insert(class);
            }
        }
        assert_eq!(seen.len(), 169);
    }

    #[test]
    fn preflop_round_follows_the_rules() {
        // 50/100 blinds, 10,000 stacks: the button can fold, call, or raise.
        let mut round = Round::preflop(50, 100, 10_000);
        assert_eq!(round.legal(), [true, true, true, true, true]);
        // Pot raise: 100 + (150 + 50) = 300; half pot: 100 + 100 = 200.
        assert_eq!(round.raise_to(POT), Some(300));
        assert_eq!(round.raise_to(HALF_POT), Some(200));
        // Button calls: the big blind still has its option.
        assert_eq!(round.apply(CALL), Outcome::Continue);
        assert_eq!(round.to_call(), 0);
        assert!(!round.legal()[FOLD]);
        assert_eq!(round.apply(CALL), Outcome::Closed);
        assert_eq!(round.total_pot(), 200);
    }

    #[test]
    fn raises_close_the_round_only_when_called() {
        let mut round = Round::preflop(50, 100, 10_000);
        assert_eq!(round.apply(POT), Outcome::Continue); // to 300
        assert_eq!(round.apply(POT), Outcome::Continue); // to 300 + (400 + 200) = 900
        assert_eq!(round.bets, [300, 900]);
        assert_eq!(round.apply(ALL_IN), Outcome::Continue);
        // Facing all-in: only fold or call.
        assert_eq!(round.legal(), [true, true, false, false, false]);
        assert_eq!(round.apply(CALL), Outcome::Closed);
        assert_eq!(round.stacks, [0, 0]);
    }

    #[test]
    fn real_raises_map_to_the_nearest_move() {
        let round = Round::preflop(50, 100, 10_000);
        assert_eq!(round.nearest(Some(220)), HALF_POT); // nearer 200 than 300 by ratio
        assert_eq!(round.nearest(Some(250)), POT); // 300 / 250 is closer than 250 / 200
        assert_eq!(round.nearest(Some(300)), POT);
        assert_eq!(round.nearest(Some(10_000)), ALL_IN);
        assert_eq!(round.nearest(None), CALL);
    }

    #[test]
    fn strategy_round_trips_through_bytes() {
        let mut strategy = Strategy::default();
        strategy.table.insert(42, [0, 255, 0, 0, 0]);
        let again = Strategy::from_bytes(&strategy.to_bytes());
        let mut rng = rand::thread_rng();
        assert_eq!(again.choose(42, [true; MOVES], &mut rng), Some(CALL));
        assert_eq!(again.choose(7, [true; MOVES], &mut rng), None);
    }

    #[test]
    fn buckets_rank_hands() {
        let mut rng = rand::thread_rng();
        let board = cards("As 7c 2d");
        let set = postflop_bucket([cards("7h")[0], cards("7d")[0]], &board, 400, &mut rng);
        let air = postflop_bucket([cards("9h")[0], cards("8d")[0]], &board, 400, &mut rng);
        assert!(set >= 8 && air <= 4, "set {set}, air {air}");
    }
}
