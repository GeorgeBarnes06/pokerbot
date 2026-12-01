//! NASH.
//!
//! The name suggests Nash-equilibrium play: ranges and frequencies chosen so no opponent can
//! exploit them, e.g. push/fold charts once stacks get short.
//!
//! # Design
//!
//! Fill this in before writing the strategy:
//!
//! - **Idea:**
//! - **Reads from `PlayerView`:**
//! - **Remembers between hands (`observe`):**
//! - **Parameters to tune:**
//! - **Expected result:** (net chips / BB per 100 against `check_call`, and in the 8-bot table)

use engine::state::Action;
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::SeedableRng;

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
#[allow(dead_code)] // remove once preflop uses them
#[rustfmt::skip]
const OPEN_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AKs", "AQs", "AJs", "ATs", "A9s", "A8s", "A7s", "A6s", "A5s", "A4s", "A3s", "A2s",
    "AKo", "AQo", "AJo", "KQo",
    "KQs", "KJs", "KTs", "QJs", "QTs", "JTs",
    "T9s", "98s", "87s", "76s",
];
/// Hands to call a single raise with.
#[allow(dead_code)]
#[rustfmt::skip]
const CALL_RANGE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AQs", "AQo", "AJs", "KQs", "KJs", "QJs", "JTs", "T9s", "98s",
];
/// Hands to re-raise for value; also the only hands that continue against a re-raise.
#[allow(dead_code)]
const THREE_BET_RANGE: &[&str] = &["AA", "KK", "QQ", "AKs", "AKo"];
/// Bluff re-raises, so a re-raise isn't always a big hand: re-raised with
/// `three_bet_bluff_rate`, called otherwise.
#[allow(dead_code)]
const THREE_BET_BLUFFS: &[&str] = &["A5s", "A4s", "A3s"];

#[allow(dead_code)] // remove once the strategy uses every field
pub struct Nash {
    rng: StdRng,             // seeded per seat by the runner; use it for all randomness
    push_fold_below_bb: f64, // at or below this many big blinds, play push/fold only
    open_size_bb: f64,       // normal preflop open size, in big blinds
    bet_fraction: f64,       // postflop bet size, as a fraction of the pot
}

impl Nash {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            push_fold_below_bb: 15.0,
            open_size_bb: 2.5,
            bet_fraction: 0.5,
        }
    }
}

#[allow(dead_code, unused_variables, clippy::ptr_arg)] // remove once decide calls these and notes is used
impl Nash {
    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // 1. Short stack (kit::stack_in_big_blinds(view) <= self.push_fold_below_bb):
        //    return self.push_or_fold(view, notes).
        // 2. Otherwise play balanced ranges: open, call or 3-bet by hand list, and use
        //    self.rng so the same hand isn't always played the same way.
        //
        // Placeholder until written:
        kit::check_or_call(view)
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

    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // Balanced betting: bet strong hands *and* some weak ones (bluffs) at the same
        // size, so the bet gives nothing away.
        //
        // 1. Rate the hand with kit::made_hand(view).
        // 2. Strong: bet self.bet_fraction of the pot.
        // 3. Weak: bluff a set share of the time (self.rng), otherwise check or fold.
        // 4. Facing a bet: call when kit::pot_odds(view) is below your estimated equity.
        //
        // Placeholder until written:
        kit::check_or_call(view)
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
