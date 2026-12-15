//! NASH.
//!
//! The name suggests Nash-equilibrium play: ranges and frequencies chosen so no opponent can
//! exploit them, e.g. push/fold charts once stacks get short.
//!
//! # Design
//!
//! - **Idea:** Balanced, opponent-blind play. Short-stacked (at or below
//!   `push_fold_below_bb`) it only goes all-in or folds: `PUSH_RANGE` first in,
//!   `CALL_PUSH_RANGE` against a raise. Deeper, it plays charts like GTO-LITE's, mixing
//!   bluff re-raises with `THREE_BET_BLUFFS`, and defending the big blind with `BB_DEFEND`
//!   against raises up to `bb_defend_max_bb`. Postflop every bet is the same size, and
//!   weak hands bluff at the balanced rate `f / (1 + 2f)` for a bet of `f` × pot, so a bet
//!   gives nothing away; medium hands defend against bets up to pot size.
//! - **Reads from `PlayerView`:** hole cards, board, own stack in big blinds, pot, amount
//!   to call, current bet and the raises made this street.
//! - **Remembers between hands (`observe`):** nothing; it ignores who it's playing.
//! - **Parameters to tune:** the six hand lists, `push_fold_below_bb` (15),
//!   `open_size_bb` (2.5), `reraise_multiple` (3), `three_bet_bluff_rate` (0.5),
//!   `bet_fraction` (0.5, giving 25% bluffs), `max_call_fraction` (0.33),
//!   `bb_defend_max_bb` (3).
//! - **Expected result:** +77.6 BB/100 against `check_call` (5,000 heads-up hands): lower
//!   than the others, because balanced bluffs lose to a player who never folds, and
//!   half-pot value bets win less from one. 7th at the 8-bot table (-21.8 BB/100
//!   over 50 seeds; RIVERRAT's raises and the trained CFR-7 cost it most). It folded
//!   87% of its big blinds; defending them helped a little (-6.2 to -4.1 over 20 seeds).

use engine::state::Action;
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::{kit, Bot};

// Short-stack charts (stack at or below `push_fold_below_bb`).

/// Hands to go all-in with when short and nobody is all-in yet (about 30% of deals).
#[rustfmt::skip]
const PUSH_RANGE: &[&str] = &[
    // every pair
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    // every suited ace, offsuit aces A7 and up
    "AKs", "AQs", "AJs", "ATs", "A9s", "A8s", "A7s", "A6s", "A5s", "A4s", "A3s", "A2s",
    "AKo", "AQo", "AJo", "ATo", "A9o", "A8o", "A7o",
    // big kings and queens
    "KQs", "KJs", "KTs", "KQo", "KJo", "QJs", "QTs", "QJo",
    // suited connectors
    "JTs", "T9s",
];
/// Hands to call someone else's all-in with when short: tighter than pushing, because
/// a call has to beat a real hand rather than win the blinds.
#[rustfmt::skip]
const CALL_PUSH_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77",
    "AKs", "AQs", "AJs", "ATs", "AKo", "AQo", "AJo", "KQs",
];

// Normal charts (deeper stacks).

/// Hands to open when nobody has raised (about 17% of deals).
#[rustfmt::skip]
const OPEN_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AKs", "AQs", "AJs", "ATs", "A9s", "A8s", "A7s", "A6s", "A5s", "A4s", "A3s", "A2s",
    "AKo", "AQo", "AJo", "KQo",
    "KQs", "KJs", "KTs", "QJs", "QTs", "JTs",
    "T9s", "98s", "87s", "76s",
];
/// Hands to call a single raise with.
#[rustfmt::skip]
const CALL_RANGE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AQs", "AQo", "AJs", "KQs", "KJs", "QJs", "JTs", "T9s", "98s",
];
/// Also called from the big blind against one small raise: balanced play defends the
/// big blind widely, since the blind already in makes the price good.
#[rustfmt::skip]
const BB_DEFEND: &[&str] = &[
    "A9s", "A8s", "A7s", "A6s", "A2s", "K9s", "QTs", "Q9s", "J9s", "T8s", "87s", "76s",
    "65s", "54s", "AJo", "ATo", "A9o", "KQo", "KJo", "KTo", "QJo", "QTo", "JTo",
];
/// Hands to re-raise for value; also the only hands that continue against a re-raise.
const THREE_BET_RANGE: &[&str] = &["AA", "KK", "QQ", "AKs", "AKo"];
/// Bluff re-raises, so a re-raise isn't always a big hand: re-raised with
/// `three_bet_bluff_rate`, called otherwise.
const THREE_BET_BLUFFS: &[&str] = &["A5s", "A4s", "A3s"];

pub struct Nash {
    rng: StdRng,               // seeded per seat by the runner; use it for all randomness
    push_fold_below_bb: f64,   // at or below this many big blinds, play push/fold only
    open_size_bb: f64,         // normal preflop open size, in big blinds
    reraise_multiple: f64,     // re-raise size, as a multiple of the raise faced
    three_bet_bluff_rate: f64, // how often THREE_BET_BLUFFS re-raise rather than call
    bet_fraction: f64,         // postflop bet size, as a fraction of the pot (one size)
    max_call_fraction: f64,    // largest medium-hand call, as a share of the pot
    bb_defend_max_bb: f64,     // the big blind defends BB_DEFEND against raises up to this
}

impl Nash {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            push_fold_below_bb: 15.0,
            open_size_bb: 2.5,
            reraise_multiple: 3.0,
            three_bet_bluff_rate: 0.5,
            bet_fraction: 0.5,
            max_call_fraction: 0.33,
            bb_defend_max_bb: 3.0,
        }
    }
}

impl Nash {
    /// Preflop: push/fold when short, otherwise the normal charts.
    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // Short stack: only all-in or fold.
        if kit::stack_in_big_blinds(view) <= self.push_fold_below_bb {
            return self.push_or_fold(view, notes);
        }

        let hand_name = kit::preflop_key(view.hole_cards); // e.g. "AKs"
        let hand = hand_name.as_str();
        let raises = kit::raises_this_street(view); // 0 = nobody has raised yet
        let open_to = (self.open_size_bb * view.blinds.big as f64) as u64; // 2.5 × 100 = 250
        let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64; // 3 × the raise

        let (label, action) = if raises == 0 {
            // Nobody has raised: open the chart's hands, check or fold the rest.
            if OPEN_RANGE.contains(&hand) {
                ("open", kit::raise_to(view, open_to))
            } else {
                ("not in range", kit::check_or_fold(view))
            }
        } else if raises == 1 {
            // One raise: re-raise for value, mix in bluff re-raises, call the middle.
            if THREE_BET_RANGE.contains(&hand) {
                ("3-bet", kit::raise_to(view, reraise_to))
            } else if THREE_BET_BLUFFS.contains(&hand) {
                // Mixed, so a re-raise isn't always a big hand.
                if self.rng.gen_bool(self.three_bet_bluff_rate) {
                    ("3-bet bluff", kit::raise_to(view, reraise_to))
                } else {
                    ("bluff hand, call", kit::check_or_call(view))
                }
            } else if CALL_RANGE.contains(&hand) {
                ("call", kit::check_or_call(view))
            } else if kit::in_big_blind(view)
                && view.current_bet as f64 <= self.bb_defend_max_bb * view.blinds.big as f64
                && BB_DEFEND.contains(&hand)
            {
                ("defend the big blind", kit::check_or_call(view))
            } else {
                ("fold", kit::check_or_fold(view))
            }
        } else if THREE_BET_RANGE.contains(&hand) {
            // Two or more raises: only the best hands continue.
            ("call re-raise", kit::check_or_call(view))
        } else {
            ("fold to re-raise", kit::check_or_fold(view))
        };

        let did = kit::describe(action);
        notes.push(format!("{hand_name}, {raises} raises: {label}, {did}"));
        action
    }

    /// Short-stack play: all-in or fold, nothing in between.
    fn push_or_fold(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // Real push/fold charts depend on seat and stack size; one list each is a start.
        let hand_name = kit::preflop_key(view.hole_cards); // e.g. "AKs"
        let hand = hand_name.as_str();
        let raises = kit::raises_this_street(view); // 0 = nobody has raised yet
        let stack_bb = kit::stack_in_big_blinds(view);

        let (label, action) = if raises == 0 && PUSH_RANGE.contains(&hand) {
            // First in: push the wide range, often just winning the blinds.
            ("push", kit::all_in(view))
        } else if raises > 0 && CALL_PUSH_RANGE.contains(&hand) {
            // Someone raised or pushed: go all-in over them, or call if that's all
            // that's left (kit::all_in calls when a raise isn't possible).
            ("call or re-push", kit::all_in(view))
        } else {
            ("fold", kit::check_or_fold(view))
        };

        let did = kit::describe(action);
        notes.push(format!(
            "short {stack_bb:.1} BB, {hand_name}, {raises} raises: {label}, {did}"
        ));
        action
    }

    /// After the flop: one bet size for strong hands and bluffs alike, with bluffs in
    /// the balanced proportion, so a bet gives nothing away.
    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        let nobody_bet = view.to_call == 0;

        // Balanced bluffing: a bet of f × pot risks f to win 1 + f, and the caller needs
        // f / (1 + 2f) equity to call. Bluffing that share leaves them nothing to gain by
        // calling or folding (half-pot bet: 0.5 / 2 = 25%).
        let f = self.bet_fraction;
        let bluff_rate = f / (1.0 + 2.0 * f);

        let (label, action) = match kit::strength(view) {
            kit::Strength::Strong => {
                if nobody_bet {
                    ("strong, bet", kit::raise_pot_fraction(view, f))
                } else {
                    ("strong, call", kit::check_or_call(view))
                }
            }
            kit::Strength::Medium => {
                // Check, and defend against bets up to pot size (pot odds up to 1/3),
                // so bluffs against it don't win automatically.
                if nobody_bet {
                    ("medium, check", kit::check_or_call(view))
                } else if kit::pot_odds(view) <= self.max_call_fraction {
                    ("medium, defend", kit::check_or_call(view))
                } else {
                    ("medium, fold", kit::check_or_fold(view))
                }
            }
            kit::Strength::Weak => {
                if nobody_bet && self.rng.gen_bool(bluff_rate) {
                    ("weak, balanced bluff", kit::raise_pot_fraction(view, f))
                } else {
                    ("weak, give up", kit::check_or_fold(view))
                }
            }
        };

        let did = kit::describe(action);
        notes.push(format!("postflop: {label}, {did}"));
        action
    }
}

impl Bot for Nash {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }
}
