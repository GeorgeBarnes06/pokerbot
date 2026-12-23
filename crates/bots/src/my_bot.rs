//! MY-BOT.
//!
//! Your own bot, built to beat the other eight. Rename it any time: the file, the struct,
//! and its entry in `lib.rs` (`CHALLENGERS` and `create`).
//!
//! # Design
//!
//! - **Idea:** Tight-aggressive like GTO-LITE (the only bot in that corner of the style
//!   map, and the most reliable winner), plus two things none of the eight use together:
//!   position (more hands from the button and cutoff, fewer under the gun) and reads on
//!   each opponent (BAYES-style counts with priors). Preflop it raises or folds and
//!   rarely just calls; postflop it decides on equity against the hands opponents likely
//!   hold, like CFR-7, but with ranges picked from what it knows about the bettor.
//! - **Preflop:** opens a range that widens with position: `EARLY_OPEN` (~12% of hands)
//!   under the gun, plus `MIDDLE_EXTRA` (~20%) in the middle, plus `LATE_EXTRA` (~33%)
//!   on the cutoff, button and small blind. Open size 2.5 BB plus 1 BB per limper.
//!   Facing one raise: re-raises `VALUE_3BET` (plus JJ, TT and AQ against a loose
//!   raiser), re-raises `BLUFF_3BET` half the time from late position or the blinds
//!   (never against a tight raiser), calls `CALL_RAISE` (only JJ, TT and AQs against a
//!   tight raiser), and from the big blind also `BB_DEFEND` against a raise of at most
//!   `bb_defend_max_bb`; folds the rest. Facing a re-raise: AA and KK raise again, QQ
//!   and AK call (raise again against a maniac), JJ, TT and AQ call against a loose
//!   re-raiser, everything else folds. Re-raised by a light re-raiser (re-raises more
//!   than `light_reraiser_above` of single raises, like CFR-7 at about 23%): raises
//!   again with `VS_LIGHT_4BET`, and with every hand it opens from late position too if
//!   they fold to that more than `bluff_4bet_above` of the time (CFR-7 folds about
//!   80%); otherwise calls with those hands.
//! - **Postflop:** equity against the opponents' likely hands: `STRONG_RANGE` after a
//!   re-raise or a bet from a tight or passive player, `RAISER_RANGE` against a raiser,
//!   `CALLER_RANGE` against players who called a preflop raise, any two cards otherwise.
//!   "Edge" is equity × players in the hand (1.0 = a fair share). With nothing to call:
//!   bet for value at `value_edge`, semi-bluff draws, c-bet the flop heads-up as the
//!   preflop raiser, otherwise check. Facing a bet: raise at `raise_edge`, call when
//!   equity beats the pot odds by `call_margin`, otherwise fold. One bet size for value
//!   and bluffs, so the size gives nothing away.
//! - **Reads from `PlayerView`:** hole cards, board, position from the button, blinds,
//!   pot, amount to call, current bet, the hand's action history and who is still in.
//! - **Remembers between hands (`observe`):** per opponent name: hands dealt, preflop
//!   raises, postflop actions and how many were bets or raises, bets faced after the
//!   flop and folds to them, single raises faced before the flop and re-raises of
//!   them, re-raises raised again and folds to that. Each rate starts at a prior worth `prior_hands` hands.
//!   Uses: always c-bet and bluff the turn against players who fold a lot; never bluff
//!   and bet bigger (and thinner) into players who rarely fold; give tight raisers and
//!   passive bettors credit for strong hands; re-raise loose raisers lighter. Against
//!   a maniac (raises more than `maniac_above` of hands, like MONTE): also re-raise
//!   `VS_MANIAC_3BET` and call `VS_MANIAC_CALL`; against their re-raise, raise again
//!   with QQ and AK and call with JJ, TT and AQ; after the flop, give their bets
//!   `CALLER_RANGE` instead of a strong range, but still a strong range when they raise
//!   a bet (MONTE never does; CFR-7, which raises enough before the flop to look like a
//!   maniac, raises bets with its best hands). Heads-up, when its own bet is raised, it
//!   plays against the best `raised_top_share` (30%) of hands on this board instead of
//!   any list of starting hands; on the river the best `river_raised_top_share` (15%)
//!   for a raise and `river_bet_top_share` (40%) for a bet.
//! - **Parameters to tune:** the hand lists; `open_size_bb` (2.5), `reraise_multiple`
//!   (3), `bluff_3bet_rate` (0.5); `samples` (300), `bet_fraction` (0.66),
//!   `big_bet_fraction` (1.0), `value_edge` (1.3), `raise_edge` (1.7), `call_margin`
//!   (0.08), `cbet_bluff_rate` (0.5), `bb_defend_max_bb` (3); the priors (`prior_hands`
//!   20, raise rate 0.12, aggression 0.3, fold rate 0.4, re-raise rate 0.04, fold to a
//!   raise over a re-raise 0.5) and the type thresholds (tight raiser below 0.08, loose
//!   above 0.2, maniac above 0.25, passive below 0.2, folder above 0.5, caller below
//!   0.3, light re-raiser above 0.12, raised again light above 0.65).
//! - **Expected result:** 1st at both MY-BOT tables over 50 seeds.
//!   `configs/my_bot.json` (MONTE sitting out): +56.5 BB/100 ± 5.5 (CFR-7 +24.0).
//!   `configs/my_bot_vs_monte.json` (MONTE in FOLDBOT's seat): +59.9 ± 4.8 (CFR-7
//!   +30.2). Ahead of CFR-7 in 69 of the 100 runs; head to head it takes +11.5 and +13.1
//!   BB/100 from it, and it beats every other bot. Raising CFR-7's light re-raises
//!   again took it from level (+36.4 and +43.0; on 50 other seeds +2.8 and +4.1);
//!   a strong range for any raise of its bet after the flop, maniac or not, added +4.8
//!   and +8.0 at its own table (two sets of 50 seeds) and nothing at MONTE's; the
//!   board-based range for raised bets added +4.1 on average over four tables (the
//!   best 15% of hands instead of 30%: +2.5); the river ranges (best 15% for a
//!   raise, 40% for a bet) added +6.3 on average over four tables, gaining at each
//!   (either alone gained at one table and lost at the other);
//!   calling them wider instead was about even, and playing the trained strategy
//!   heads-up did worse (+27.1 and +38.1, with or without shifting it by the reads). Before the field's fixes: +69.4 and
//!   +75.3; after the first round +58.6 and +64.9; RIVERRAT's raises then gave it more
//!   (+73.6 and +79.3), until CFR-7 was trained.
//!   Tuning (10 to 20 seeds per setting): `call_margin` 0.08 beat 0.03 and 0.0; a
//!   ¾-pot bet, a 0.8 c-bet rate, `value_edge` 1.45 and `raise_edge` 1.5 each looked
//!   better alone, but not together, and none clearly beat the noise. The maniac read
//!   took the MONTE table from +52.7 to +63.9 (its own table: +64.4 to +67.4);
//!   `maniac_above` 0.3 scored about the same, 0.4 lost most of the gain. It folded 84%
//!   of its big blinds (-10.5 BB/100); defending `BB_DEFEND` against raises up to 3 BB
//!   took the MONTE table to +71.1 and its own to +77.2 (20 seeds). Up to 4 BB was
//!   within noise of that. Folding JJ, TT and AQ to CFR-7's frequent re-raises cost
//!   about 3 BB/100; calling them against loose re-raisers took the MONTE table to
//!   +84.4 and its own to +78.5 (20 seeds).

use std::collections::HashMap;

use engine::card::Card;
use engine::deck::Deck;
use engine::evaluator::evaluate_best;
use engine::log::HandLog;
use engine::state::{Action, PlayerStatus, Street};
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

use crate::{kit, Bot};

/// Opened from any position (about 12% of hands).
#[rustfmt::skip]
const EARLY_OPEN: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66",
    "AKs", "AQs", "AJs", "ATs", "KQs", "KJs", "QJs", "JTs",
    "AKo", "AQo", "AJo", "KQo",
];
/// Also opened from the middle seats (about 20% in all).
#[rustfmt::skip]
const MIDDLE_EXTRA: &[&str] = &[
    "55", "44", "33", "22",
    "A9s", "A8s", "A5s", "A4s", "A3s", "A2s", "KTs", "QTs", "T9s", "98s",
    "ATo", "KJo",
];
/// Also opened from the cutoff, button and small blind (about 33% in all).
#[rustfmt::skip]
const LATE_EXTRA: &[&str] = &[
    "A7s", "A6s", "K9s", "Q9s", "J9s", "T8s", "87s", "76s", "65s",
    "A9o", "A8o", "KTo", "QJo", "QTo", "JTo",
];
/// Re-raised for value against one raise; also the only hands that continue against two.
const VALUE_3BET: &[&str] = &["AA", "KK", "QQ", "AKs", "AKo"];
/// Re-raised as a bluff half the time from late position or the blinds (they block aces).
const BLUFF_3BET: &[&str] = &["A5s", "A4s", "A3s"];
/// Also re-raised against a maniac's raise (they raise far too many hands).
#[rustfmt::skip]
const VS_MANIAC_3BET: &[&str] = &["JJ", "TT", "99", "AQs", "AQo", "AJs", "KQs"];
/// Raised again against a re-raise from someone who re-raises light.
const VS_LIGHT_4BET: &[&str] = &["AA", "KK", "QQ", "JJ", "AKs", "AKo", "AQs"];
/// Also called against a maniac's raise.
#[rustfmt::skip]
const VS_MANIAC_CALL: &[&str] = &[
    "55", "44", "ATo", "AJo", "KQo", "KJo", "A9s", "A8s", "KTs", "QTs", "98s",
];
/// Also called from the big blind against one small raise: it already has a big blind
/// in, so the price is good enough for any hand that plays well after the flop.
#[rustfmt::skip]
const BB_DEFEND: &[&str] = &[
    "55", "44", "33", "22",
    "A9s", "A8s", "A7s", "A6s", "A5s", "A4s", "A3s", "A2s",
    "KTs", "K9s", "QTs", "Q9s", "J9s", "T8s", "98s", "87s", "76s", "65s", "54s",
    "AJo", "ATo", "A9o", "KQo", "KJo", "KTo", "QJo", "QTo", "JTo",
];
/// Called against one raise.
#[rustfmt::skip]
const CALL_RAISE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66",
    "AQs", "AJs", "ATs", "KQs", "KJs", "QJs", "JTs", "T9s",
    "AQo",
];

/// Hands assumed for an opponent who called a preflop raise (and never raised).
#[rustfmt::skip]
const CALLER_RANGE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AQs", "AJs", "ATs", "A9s", "A8s", "A5s", "A4s", "KQs", "KJs", "KTs", "QJs", "QTs",
    "JTs", "J9s", "T9s", "98s", "87s", "76s", "65s",
    "AQo", "AJo", "ATo", "KQo", "KJo", "QJo",
];
/// Hands assumed for an opponent who has raised this hand.
#[rustfmt::skip]
const RAISER_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AKs", "AQs", "AJs", "ATs", "A9s", "A5s", "A4s", "AKo", "AQo", "AJo", "ATo",
    "KQs", "KJs", "KTs", "KQo", "KJo", "QJs", "QTs", "JTs", "T9s", "98s", "87s",
];
/// Hands assumed after a re-raise, or a raise from a very tight or passive player.
const STRONG_RANGE: &[&str] = &["AA", "KK", "QQ", "JJ", "TT", "AKs", "AKo", "AQs"];

/// What MY-BOT has seen one opponent do, counted in `observe`.
#[derive(Clone, Debug, Default)]
struct OpponentStats {
    hands: u32,               // hands dealt in
    raised_preflop: u32,      // hands they raised before the flop
    postflop_actions: u32,    // actions after the flop
    postflop_aggressive: u32, // ...that were bets or raises
    faced_bet: u32,           // times they faced a bet after the flop
    folded_to_bet: u32,       // ...and folded
    faced_one_raise: u32,     // times they acted before the flop facing exactly one raise
    reraised: u32,            // ...and re-raised
    faced_4bet: u32,          // times their re-raise was raised again
    folded_to_4bet: u32,      // ...and they folded
}

/// What the numbers say about one opponent, each blended with a prior so a few hands
/// don't swing it.
#[derive(Clone, Copy, Debug)]
struct Read {
    raise_rate: f64,   // share of hands raised preflop
    aggression: f64,   // share of postflop actions that are bets or raises
    fold_rate: f64,    // share of postflop bets folded to
    reraise_rate: f64, // share of single raises they re-raise before the flop
    fold_to_4bet: f64, // share of raises over their re-raise that they fold to
}

/// Where this seat acts from: the later, the more hands it can play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Position {
    /// The first seats after the big blind: most players still to act.
    Early,
    Middle,
    /// The cutoff and the button: few or no players left to act after it.
    Late,
    SmallBlind,
    BigBlind,
}

impl Position {
    fn of(view: &PlayerView) -> Position {
        let dealt = view
            .seats
            .iter()
            .filter(|s| s.status != PlayerStatus::Busted)
            .count();
        let after_button = kit::seats_after_button(view); // 0 button, 1 SB, 2 BB
        if dealt == 2 {
            // Heads-up the button is the small blind.
            return if after_button == 0 {
                Position::SmallBlind
            } else {
                Position::BigBlind
            };
        }
        match after_button {
            0 => Position::Late,
            1 => Position::SmallBlind,
            2 => Position::BigBlind,
            _ => match dealt - after_button {
                1 => Position::Late,       // cutoff: one seat before the button
                2 | 3 => Position::Middle, // hijack and the seat before it
                _ => Position::Early,
            },
        }
    }

    fn name(self) -> &'static str {
        match self {
            Position::Early => "early",
            Position::Middle => "middle",
            Position::Late => "late",
            Position::SmallBlind => "small blind",
            Position::BigBlind => "big blind",
        }
    }
}

pub struct MyBot {
    rng: StdRng, // seeded per seat by the runner; use it for all randomness

    // What it knows
    seat: Option<usize>,                       // own seat, learned in decide
    opponents: HashMap<String, OpponentStats>, // by player name (stable across hands)

    // Preflop sizes and mixes
    open_size_bb: f64,     // open raise, in big blinds, before limpers
    reraise_multiple: f64, // re-raise size, as a multiple of the raise faced
    bluff_3bet_rate: f64,  // share of BLUFF_3BET hands re-raised (else folded)

    // Postflop
    samples: u32,          // run-outs per equity estimate
    bet_fraction: f64,     // the one bet size, as a fraction of the pot
    big_bet_fraction: f64, // value bet size against players who rarely fold
    value_edge: f64,       // bet for value when equity × players in hand is at least this
    raise_edge: f64,       // raise a bet when equity × players in hand is at least this
    call_margin: f64,      // equity needed above the pot odds to call
    cbet_bluff_rate: f64,  // how often a missed preflop raiser bets the flop heads-up

    // Reads
    prior_hands: f64,            // how many pretend hands each prior is worth
    prior_raise_rate: f64,       // assumed preflop raise rate with no data
    prior_aggression: f64,       // assumed postflop aggression with no data
    prior_fold_rate: f64,        // assumed fold-to-bet rate with no data
    tight_raiser_below: f64,     // raise rate below which a raise means a strong hand
    loose_raiser_above: f64,     // raise rate above which raises are often light
    maniac_above: f64,           // raise rate above which raises are mostly light
    bb_defend_max_bb: f64,       // the big blind defends BB_DEFEND against raises up to this
    passive_below: f64,          // aggression below which a bet means a strong hand
    folder_above: f64,           // fold rate above which it bluffs them
    caller_below: f64,           // fold rate below which it never bluffs and bets bigger
    prior_reraise_rate: f64,     // assumed re-raise rate with no data
    light_reraiser_above: f64,   // re-raise rate above which re-raises are often light
    raised_top_share: f64,       // heads-up, its bet raised: the raiser's share of the best hands
    river_raised_top_share: f64, // ...on the river
    river_bet_top_share: f64,    // heads-up, facing a river bet: the bettor's share
    prior_fold_to_4bet: f64,     // assumed fold rate to a raise over a re-raise
    bluff_4bet_above: f64,       // fold-to-4bet rate above which it raises light re-raisers light
}

impl MyBot {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            open_size_bb: 2.5,
            reraise_multiple: 3.0,
            bluff_3bet_rate: 0.5,
            samples: 300,
            bet_fraction: 0.66,
            big_bet_fraction: 1.0,
            value_edge: 1.3,
            raise_edge: 1.7,
            call_margin: 0.08,
            cbet_bluff_rate: 0.5,
            prior_hands: 20.0,
            prior_raise_rate: 0.12,
            prior_aggression: 0.3,
            prior_fold_rate: 0.4,
            tight_raiser_below: 0.08,
            loose_raiser_above: 0.2,
            maniac_above: 0.25,
            bb_defend_max_bb: 3.0,
            passive_below: 0.2,
            folder_above: 0.5,
            caller_below: 0.3,
            prior_reraise_rate: 0.04,
            light_reraiser_above: 0.12,
            raised_top_share: 0.3,
            river_raised_top_share: 0.15,
            river_bet_top_share: 0.4,
            prior_fold_to_4bet: 0.5,
            bluff_4bet_above: 0.65,
            seat: None,
            opponents: HashMap::new(),
        }
    }
}

impl MyBot {
    /// True with the given probability, using the bot's seeded rng.
    fn mix(&mut self, probability: f64) -> bool {
        self.rng.gen_bool(probability.clamp(0.0, 1.0))
    }

    /// Would it open this hand from here when nobody has raised?
    fn opens(hand: &str, position: Position) -> bool {
        let lists: &[&[&str]] = match position {
            Position::Early => &[EARLY_OPEN],
            Position::Middle | Position::BigBlind => &[EARLY_OPEN, MIDDLE_EXTRA],
            Position::Late | Position::SmallBlind => &[EARLY_OPEN, MIDDLE_EXTRA, LATE_EXTRA],
        };
        lists.iter().any(|list| list.contains(&hand))
    }

    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        let hand_name = kit::preflop_key(view.hole_cards);
        let hand = hand_name.as_str();
        let position = Position::of(view);
        let raises = kit::raises_this_street(view);
        let big = view.blinds.big as f64;

        let action = match raises {
            // Nobody has raised: open the position's range, bigger with each limper.
            0 => {
                let limpers = kit::actions_this_street(view)
                    .filter(|a| a.action == Action::Call)
                    .count();
                if Self::opens(hand, position) {
                    let to = (self.open_size_bb + limpers as f64) * big;
                    kit::raise_to(view, to as u64)
                } else {
                    kit::check_or_fold(view) // the big blind checks for free
                }
            }
            // One raise: re-raise the best, sometimes bluff from late, call a few, fold.
            1 => {
                // Adjust to the raiser: a tight raiser has it, a loose one often doesn't.
                let raise_rate = self
                    .last_raiser(view)
                    .map(|name| self.read(name).raise_rate)
                    .unwrap_or(self.prior_raise_rate);
                let tight = raise_rate < self.tight_raiser_below;
                let loose = raise_rate > self.loose_raiser_above;
                let maniac = raise_rate > self.maniac_above;
                let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64;
                let can_bluff = matches!(
                    position,
                    Position::Late | Position::SmallBlind | Position::BigBlind
                );
                let bluff =
                    can_bluff && BLUFF_3BET.contains(&hand) && self.mix(self.bluff_3bet_rate);
                let value = VALUE_3BET.contains(&hand)
                    || (loose && matches!(hand, "JJ" | "TT" | "AQs" | "AQo"))
                    || (maniac && VS_MANIAC_3BET.contains(&hand));
                if value || (bluff && !tight) {
                    kit::raise_to(view, reraise_to)
                } else if (CALL_RAISE.contains(&hand)
                    && !(tight && !matches!(hand, "JJ" | "TT" | "AQs")))
                    || (maniac && VS_MANIAC_CALL.contains(&hand))
                    || (position == Position::BigBlind
                        && view.current_bet as f64 <= self.bb_defend_max_bb * big
                        && BB_DEFEND.contains(&hand))
                {
                    kit::check_or_call(view)
                } else {
                    kit::check_or_fold(view)
                }
            }
            // A re-raise or more: only the very top keeps going, a little more of it
            // against a loose re-raiser, and more again against a maniac.
            _ => {
                let raise_rate = self
                    .last_raiser(view)
                    .map(|name| self.read(name).raise_rate)
                    .unwrap_or(self.prior_raise_rate);
                let loose = raise_rate > self.loose_raiser_above;
                let maniac = raise_rate > self.maniac_above;
                let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64;
                // Re-raised by someone who re-raises single raises far too often (like
                // CFR-7, about one time in four): their range is wide, so raise again
                // with the top and call with the hands that open.
                let reraiser = self.last_raiser(view).map(|name| self.read(name));
                let light = raises == 2
                    && reraiser.is_some_and(|r| r.reraise_rate > self.light_reraiser_above);
                if light {
                    // If they also fold to another raise often enough (CFR-7 folds about
                    // 80%), raise again with every hand it opens: risking about 1.8 to win
                    // 1, that pays when they fold over 63%. Otherwise call with those hands.
                    let folds = reraiser.is_some_and(|r| r.fold_to_4bet > self.bluff_4bet_above);
                    let playable = Self::opens(hand, Position::Late);
                    let action = if VS_LIGHT_4BET.contains(&hand) || (folds && playable) {
                        kit::raise_to(view, reraise_to)
                    } else if playable {
                        kit::check_or_call(view)
                    } else {
                        kit::check_or_fold(view)
                    };
                    notes.push(format!(
                        "{hand_name} from {}, re-raised by a light re-raiser: {}",
                        position.name(),
                        kit::describe(action)
                    ));
                    return action;
                }
                match hand {
                    "AA" | "KK" => kit::raise_to(view, reraise_to),
                    "QQ" | "AKs" | "AKo" if maniac => kit::raise_to(view, reraise_to),
                    "QQ" | "AKs" | "AKo" => kit::check_or_call(view),
                    "JJ" | "TT" | "AQs" | "AQo" if loose => kit::check_or_call(view),
                    _ => kit::check_or_fold(view),
                }
            }
        };

        notes.push(format!(
            "{hand_name} from {}, {raises} raises: {}",
            position.name(),
            kit::describe(action)
        ));
        action
    }

    /// After the flop: equity against the hands opponents likely hold, then bet, call
    /// or fold on that, with the bluffs and bet size adjusted to the main opponent.
    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        let players = kit::players_in_hand(view);
        let (mut range_name, range) = self.likely_range(view);
        // Heads-up, its bet raised: the raiser holds one of the best hands on this board
        // (CFR-7 raises with sets and better, which no list of starting hands captures).
        // On the river a bet means a made hand too: the best hands on this board, fewer of
        // them for a raise.
        let heads_up_bet = players == 2 && view.to_call > 0;
        let raised = heads_up_bet && kit::raises_this_street(view) >= 2;
        let river = view.street == Street::River;
        let share = match (raised, river) {
            (true, true) => self.river_raised_top_share,
            (true, false) => self.raised_top_share,
            (false, true) if heads_up_bet => self.river_bet_top_share,
            _ => 0.0,
        };
        let equity = if share > 0.0 {
            range_name = if raised {
                "the best hands on this board (raised)"
            } else {
                "the best hands on this board (river bet)"
            };
            equity_vs_top(view, share, self.samples, &mut self.rng)
        } else {
            match range {
                Some(hands) => {
                    kit::equity_vs_range(view, players - 1, hands, self.samples, &mut self.rng)
                }
                None => kit::equity_vs_random(view, players - 1, self.samples, &mut self.rng),
            }
        };
        // Equity compared with a fair share: 1.0 means exactly its share of the pot.
        let edge = equity * players as f64;

        // The opponent to adjust to: the last raiser still in, or the only one left.
        let opponent = self.main_opponent(view);
        let read = opponent.map(|name| self.read(name));
        let fold_rate = read.map_or(self.prior_fold_rate, |r| r.fold_rate);
        let folder = players == 2 && fold_rate > self.folder_above;
        let caller = players == 2 && fold_rate < self.caller_below;
        let draw = view.street != Street::River
            && (kit::has_flush_draw(view) || kit::has_straight_draw(view));

        let (label, action) = if view.to_call == 0 {
            // Nobody has bet: bet for value, semi-bluff draws, c-bet bluff, or check.
            let value_edge = if caller {
                self.value_edge - 0.15
            } else {
                self.value_edge
            };
            let raised_preflop = view.history.iter().any(|a| {
                a.seat == view.seat
                    && a.street == Street::Preflop
                    && matches!(a.action, Action::Raise { .. })
            });
            let cbet_spot =
                raised_preflop && view.street == Street::Flop && players == 2 && !caller;
            let cbet_rate = if folder { 1.0 } else { self.cbet_bluff_rate };
            if edge >= value_edge {
                let size = if caller {
                    self.big_bet_fraction
                } else {
                    self.bet_fraction
                };
                ("value bet", kit::raise_pot_fraction(view, size))
            } else if draw && !caller && players <= 3 {
                (
                    "semi-bluff",
                    kit::raise_pot_fraction(view, self.bet_fraction),
                )
            } else if cbet_spot && self.mix(cbet_rate) {
                ("c-bet", kit::raise_pot_fraction(view, self.bet_fraction))
            } else if folder && view.street == Street::Turn && self.mix(0.3) {
                (
                    "bluff a folder",
                    kit::raise_pot_fraction(view, self.bet_fraction),
                )
            } else {
                ("check", kit::check_or_call(view))
            }
        } else {
            // Facing a bet: raise the best hands, call when the price is right, else fold.
            let raises = kit::raises_this_street(view);
            if edge >= self.raise_edge && raises < 3 {
                (
                    "raise for value",
                    kit::raise_pot_fraction(view, self.bet_fraction),
                )
            } else if equity >= kit::pot_odds(view) + self.call_margin {
                ("priced in, call", kit::check_or_call(view))
            } else {
                ("fold", kit::check_or_fold(view))
            }
        };

        notes.push(format!(
            "equity {equity:.2} vs {range_name} ({players} in), folds {fold_rate:.2}: {label}, {}",
            kit::describe(action)
        ));
        action
    }

    /// The hands opponents likely hold, from how the hand has gone and who they are.
    /// `None` means any two cards.
    fn likely_range(&self, view: &PlayerView) -> (&'static str, Option<&'static [&'static str]>) {
        // A maniac raises far too many hands: a bet from one means less.
        let maniac = self
            .last_raiser(view)
            .is_some_and(|name| self.read(name).raise_rate > self.maniac_above);
        // A raise over a bet after the flop means strength even from a maniac: MONTE
        // never raises a bet, and CFR-7's trained raises come from its best hands.
        if kit::raises_this_street(view) >= 2 {
            return ("strong range (re-raised)", Some(STRONG_RANGE));
        }
        if maniac {
            return ("caller's range (maniac)", Some(CALLER_RANGE));
        }
        if let Some(name) = self.last_raiser(view) {
            let read = self.read(name);
            // Bets from players who rarely bet or raise mean strength.
            let raised_now = kit::actions_this_street(view)
                .any(|a| a.seat != view.seat && matches!(a.action, Action::Raise { .. }));
            if raised_now && read.aggression < self.passive_below {
                return ("strong range (passive bettor)", Some(STRONG_RANGE));
            }
            if read.raise_rate < self.tight_raiser_below {
                return ("strong range (tight raiser)", Some(STRONG_RANGE));
            }
            return ("raiser's range", Some(RAISER_RANGE));
        }
        let anyone_raised_preflop = view
            .history
            .iter()
            .any(|a| a.street == Street::Preflop && matches!(a.action, Action::Raise { .. }));
        if anyone_raised_preflop {
            ("caller's range", Some(CALLER_RANGE))
        } else {
            ("any two cards", None)
        }
    }

    /// Whether `seat` is an opponent still in the hand.
    fn opponent_in(view: &PlayerView, seat: usize) -> bool {
        seat != view.seat
            && view.seats.iter().any(|s| {
                s.seat == seat && matches!(s.status, PlayerStatus::Active | PlayerStatus::AllIn)
            })
    }

    /// The latest opponent to bet or raise this hand who is still in it.
    fn last_raiser<'a>(&self, view: &'a PlayerView) -> Option<&'a str> {
        view.history
            .iter()
            .rev()
            .filter(|a| matches!(a.action, Action::Raise { .. }) && Self::opponent_in(view, a.seat))
            .map(|a| view.seats[a.seat].name.as_str())
            .next()
    }

    /// The opponent to adjust to: the last raiser still in, or the only opponent left.
    fn main_opponent<'a>(&self, view: &'a PlayerView) -> Option<&'a str> {
        self.last_raiser(view).or_else(|| {
            let mut left = view
                .seats
                .iter()
                .filter(|s| Self::opponent_in(view, s.seat));
            match (left.next(), left.next()) {
                (Some(only), None) => Some(only.name.as_str()),
                _ => None,
            }
        })
    }

    /// What the counts say about `name`, each rate pulled towards its prior:
    /// `(seen + prior × prior_hands) / (chances + prior_hands)`.
    fn read(&self, name: &str) -> Read {
        let blend = |seen: u32, chances: u32, prior: f64| {
            (seen as f64 + prior * self.prior_hands) / (chances as f64 + self.prior_hands)
        };
        let s = self.opponents.get(name).cloned().unwrap_or_default();
        Read {
            raise_rate: blend(s.raised_preflop, s.hands, self.prior_raise_rate),
            aggression: blend(
                s.postflop_aggressive,
                s.postflop_actions,
                self.prior_aggression,
            ),
            fold_rate: blend(s.folded_to_bet, s.faced_bet, self.prior_fold_rate),
            reraise_rate: blend(s.reraised, s.faced_one_raise, self.prior_reraise_rate),
            fold_to_4bet: blend(s.folded_to_4bet, s.faced_4bet, self.prior_fold_to_4bet),
        }
    }
}

/// Equity heads-up against an opponent holding one of the best `share` of hands on this
/// board (ranked by what they make now), by `samples` random run-outs.
fn equity_vs_top(view: &PlayerView, share: f64, samples: u32, rng: &mut StdRng) -> f64 {
    let known: Vec<Card> = view.hole_cards.iter().chain(&view.board).copied().collect();
    let deck: Vec<Card> = Deck::new()
        .cards
        .into_iter()
        .filter(|c| !known.contains(c))
        .collect();
    let mut combos: Vec<([Card; 2], _)> = Vec::new();
    for (i, &a) in deck.iter().enumerate() {
        for &b in &deck[i + 1..] {
            let cards: Vec<Card> = [a, b].iter().chain(&view.board).copied().collect();
            combos.push(([a, b], evaluate_best(&cards)));
        }
    }
    combos.sort_by_key(|c| std::cmp::Reverse(c.1));
    let keep = ((combos.len() as f64 * share).ceil() as usize).clamp(1, combos.len());
    let top = &combos[..keep];

    let needed = 5 - view.board.len();
    let mut won = 0.0;
    for _ in 0..samples {
        let (theirs, _) = top.choose(rng).expect("at least one hand");
        let mut rest: Vec<Card> = deck
            .iter()
            .filter(|c| !theirs.contains(c))
            .copied()
            .collect();
        let (more, _) = rest.partial_shuffle(rng, needed);
        let board: Vec<Card> = view.board.iter().chain(more.iter()).copied().collect();
        let mine: Vec<Card> = view.hole_cards.iter().chain(&board).copied().collect();
        let them: Vec<Card> = theirs.iter().chain(&board).copied().collect();
        won += match evaluate_best(&mine).cmp(&evaluate_best(&them)) {
            std::cmp::Ordering::Greater => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Less => 0.0,
        };
    }
    won / samples as f64
}

impl Bot for MyBot {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        self.seat = Some(view.seat);
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }

    fn observe(&mut self, log: &HandLog) {
        // Count what every opponent did this hand.
        for player in &log.seats {
            if Some(player.seat) == self.seat {
                continue;
            }
            let stats = self.opponents.entry(player.name.clone()).or_default();
            stats.hands += 1;
            let raised = log.actions.iter().any(|a| {
                a.seat == player.seat
                    && a.street == Street::Preflop
                    && matches!(a.action, Action::Raise { .. })
            });
            if raised {
                stats.raised_preflop += 1;
            }
        }

        // Before the flop: who re-raised a single raise, out of the times they faced one.
        let mut raises = 0;
        let mut reraiser = None; // who made the second raise
        for action in log.actions.iter().filter(|a| a.street == Street::Preflop) {
            let reraise = matches!(action.action, Action::Raise { .. });
            if raises == 3 && Some(action.seat) == reraiser {
                if let Some(player) = log.seats.iter().find(|s| s.seat == action.seat) {
                    let stats = self.opponents.entry(player.name.clone()).or_default();
                    stats.faced_4bet += 1;
                    if action.action == Action::Fold {
                        stats.folded_to_4bet += 1;
                    }
                }
                reraiser = None;
            }
            if reraise && raises == 1 {
                reraiser = Some(action.seat);
            }
            if raises == 1 && Some(action.seat) != self.seat {
                if let Some(player) = log.seats.iter().find(|s| s.seat == action.seat) {
                    let stats = self.opponents.entry(player.name.clone()).or_default();
                    stats.faced_one_raise += 1;
                    if reraise {
                        stats.reraised += 1;
                    }
                }
            }
            if reraise {
                raises += 1;
            }
        }

        // After the flop, in order: a bet on a street means later actors face one.
        let mut street = Street::Preflop;
        let mut bet_seen = false;
        for action in log.actions.iter().filter(|a| a.street != Street::Preflop) {
            if action.street != street {
                street = action.street;
                bet_seen = false;
            }
            let aggressive = matches!(action.action, Action::Raise { .. });
            if Some(action.seat) != self.seat {
                let name = &log
                    .seats
                    .iter()
                    .find(|s| s.seat == action.seat)
                    .map(|s| s.name.clone());
                if let Some(name) = name {
                    let stats = self.opponents.entry(name.clone()).or_default();
                    stats.postflop_actions += 1;
                    if aggressive {
                        stats.postflop_aggressive += 1;
                    }
                    if bet_seen {
                        stats.faced_bet += 1;
                        if action.action == Action::Fold {
                            stats.folded_to_bet += 1;
                        }
                    }
                }
            }
            if aggressive {
                bet_seen = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_with(hole: &str, board: &str) -> PlayerView {
        use engine::state::{Blinds, GameState, Player};
        let players = (0..2)
            .map(|seat| Player::new(seat, format!("P{seat}"), 1000))
            .collect();
        let blinds = Blinds {
            small: 5,
            big: 10,
            ante: 0,
        };
        let mut state = GameState::new(players, 0, blinds);
        state.start_hand(1);
        let mut view = state.current_view(&[]).unwrap();
        let parse = |text: &str| -> Vec<Card> {
            text.split_whitespace()
                .map(|c| c.parse().unwrap())
                .collect()
        };
        let hole = parse(hole);
        view.hole_cards = [hole[0], hole[1]];
        view.board = parse(board);
        view
    }

    #[test]
    fn the_best_hands_on_the_board_beat_top_pair() {
        let mut rng = StdRng::seed_from_u64(1);
        // River, top pair top kicker: well ahead of a random hand, less so of the best
        // 30% (many of them weaker aces), behind the best 10% (two pair and up).
        let top_pair = view_with("Ah Kd", "As 9c 6d 3h 2c");
        let any = kit::equity_vs_random(&top_pair, 1, 2_000, &mut rng);
        let top_30 = equity_vs_top(&top_pair, 0.3, 2_000, &mut rng);
        let top_10 = equity_vs_top(&top_pair, 0.1, 2_000, &mut rng);
        assert!(any > 0.85, "against any: {any}");
        assert!(top_30 < any - 0.1, "against the best 30%: {top_30}");
        assert!(top_10 < 0.5, "against the best 10%: {top_10}");
        // The nut straight on that board beats nearly all of them.
        let nuts = view_with("5h 4d", "As 9c 6d 3h 2c");
        assert!(equity_vs_top(&nuts, 0.3, 2_000, &mut rng) > 0.95);
    }

    #[test]
    fn ranges_widen_with_position() {
        let count = |position| {
            ["AA", "77", "A5s", "K9s", "QJo", "72o"]
                .iter()
                .filter(|h| MyBot::opens(h, position))
                .count()
        };
        assert!(count(Position::Early) < count(Position::Middle));
        assert!(count(Position::Middle) < count(Position::Late));
        assert!(!MyBot::opens("72o", Position::Late));
    }

    #[test]
    fn hand_lists_have_no_repeats() {
        let all: Vec<&str> = [EARLY_OPEN, MIDDLE_EXTRA, LATE_EXTRA].concat();
        let mut sorted = all.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len());
    }

    #[test]
    fn reads_start_at_the_priors_and_move_with_data() {
        let mut bot = MyBot::new(1);
        let unknown = bot.read("NOBODY");
        assert!((unknown.fold_rate - bot.prior_fold_rate).abs() < 1e-9);
        assert!((unknown.raise_rate - bot.prior_raise_rate).abs() < 1e-9);

        // Seen folding to every one of 80 bets: the read moves most of the way to 1.0.
        bot.opponents.insert(
            "FOLDER".into(),
            OpponentStats {
                faced_bet: 80,
                folded_to_bet: 80,
                ..Default::default()
            },
        );
        let folder = bot.read("FOLDER").fold_rate;
        assert!(folder > 0.85 && folder < 1.0);
    }

    #[test]
    fn maniac_lists_only_add_hands() {
        let base: Vec<&str> = [VALUE_3BET, CALL_RAISE].concat();
        let extra: Vec<&str> = [VS_MANIAC_3BET, VS_MANIAC_CALL].concat();
        // The 3-bet list moves hands up from calling; the call list must be new hands.
        assert!(VS_MANIAC_CALL.iter().all(|h| !base.contains(h)));
        assert!(VS_MANIAC_3BET.iter().all(|h| !VALUE_3BET.contains(h)));
        let mut sorted = extra.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), extra.len());
    }

    #[test]
    fn big_blind_defence_only_adds_hands() {
        assert!(BB_DEFEND
            .iter()
            .all(|h| !CALL_RAISE.contains(h) && !VALUE_3BET.contains(h)));
        let mut sorted = BB_DEFEND.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), BB_DEFEND.len());
    }

    #[test]
    fn re_raise_reads_need_data_to_cross_their_lines() {
        let mut bot = MyBot::new(1);
        let unknown = bot.read("NOBODY");
        assert!(unknown.reraise_rate < bot.light_reraiser_above);
        assert!(unknown.fold_to_4bet < bot.bluff_4bet_above);

        // Re-raised 23 of 100 single raises and folded 8 of 10 raises over that, like
        // CFR-7: a light re-raiser who can be raised again light.
        bot.opponents.insert(
            "LIGHT".into(),
            OpponentStats {
                faced_one_raise: 100,
                reraised: 23,
                faced_4bet: 10,
                folded_to_4bet: 8,
                ..Default::default()
            },
        );
        let light = bot.read("LIGHT");
        assert!(light.reraise_rate > bot.light_reraiser_above);
        // 10 raises isn't enough on its own: (8 + 0.5 × 20) / 30 = 0.6.
        assert!(light.fold_to_4bet < bot.bluff_4bet_above);
        bot.opponents.get_mut("LIGHT").unwrap().faced_4bet = 40;
        bot.opponents.get_mut("LIGHT").unwrap().folded_to_4bet = 32;
        assert!(bot.read("LIGHT").fold_to_4bet > bot.bluff_4bet_above);
    }

    #[test]
    fn a_maniac_takes_more_than_a_few_hands_to_spot() {
        let mut bot = MyBot::new(1);
        let raiser = |hands, raised_preflop| OpponentStats {
            hands,
            raised_preflop,
            ..Default::default()
        };
        // Raised 5 of 10: could be luck, the prior still holds it under the line.
        bot.opponents.insert("NEW".into(), raiser(10, 5));
        assert!(bot.read("NEW").raise_rate < bot.maniac_above);
        // Raised 50 of 100: a maniac.
        bot.opponents.insert("WILD".into(), raiser(100, 50));
        assert!(bot.read("WILD").raise_rate > bot.maniac_above);
    }
}
