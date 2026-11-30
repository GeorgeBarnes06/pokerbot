//! GTO-LITE.
//!
//! The name suggests a simplified game-theory-optimal strategy: fixed preflop range charts,
//! a few standard bet sizes, and mixed (randomised) choices in close spots.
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
use rand::{Rng, SeedableRng};

use crate::{kit, Bot};

/// Hands to open when nobody has raised (about 17% of deals).
#[rustfmt::skip]
const OPEN_RANGE: &[&str] = &[
    // every pair
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    // suited aces
    "AKs", "AQs", "AJs", "ATs", "A9s", "A8s", "A7s", "A6s", "A5s", "A4s", "A3s", "A2s",
    // offsuit aces and kings
    "AKo", "AQo", "AJo", "KQo",
    // suited picture cards
    "KQs", "KJs", "KTs", "QJs", "QTs", "JTs",
    // suited connectors
    "T9s", "98s", "87s", "76s",
];
/// Hands to call a single raise with.
#[rustfmt::skip]
const CALL_RANGE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AQs", "AQo", "AJs", "KQs", "KJs", "QJs", "JTs", "T9s", "98s",
];
/// Hands to re-raise (3-bet) with every time; also the only hands that call a re-raise.
const THREE_BET_RANGE: &[&str] = &["AA", "KK", "QQ", "AKs", "AKo"];
/// Bluff re-raises: re-raised half the time (mix), called otherwise.
const THREE_BET_BLUFFS: &[&str] = &["A5s", "A4s"];

#[allow(dead_code)] // remove once the strategy uses every field
pub struct GtoLite {
    rng: StdRng,          // seeded per seat by the runner; use it for all randomness
    open_size_bb: f64,    // preflop open size, in big blinds
    small_bet: f64,       // small postflop bet, as a fraction of the pot
    big_bet: f64,         // big postflop bet, as a fraction of the pot
    bluff_frequency: f64, // share of weak hands that bet anyway
}

impl GtoLite {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            open_size_bb: 2.5,
            small_bet: 0.33,
            big_bet: 0.75,
            bluff_frequency: 0.3,
        }
    }
}

#[allow(dead_code, unused_variables, clippy::ptr_arg)] // remove once decide calls these and notes is used
impl GtoLite {
    /// True with the given probability, using the bot's seeded rng. For mixed
    /// choices: `if self.mix(0.3) { bluff }`.
    fn mix(&mut self, probability: f64) -> bool {
        self.rng.gen_bool(probability.clamp(0.0, 1.0))
    }

    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // Chart-based: look the hand up in the lists. The more raises so far, the
        // stronger the hand must be to keep playing.
        let hand_name = kit::preflop_key(view.hole_cards); // e.g. "AKs"
        let hand = hand_name.as_str(); // &str, to compare with the lists
        let raises = kit::raises_this_street(view); // 0 = nobody has raised yet

        let open_to = (self.open_size_bb * view.blinds.big as f64) as u64; // 2.5 × 100 = 250
        let reraise_to = (3.0 * view.current_bet as f64) as u64; // 3 × the raise faced

        let action = if raises == 0 {
            // Nobody has raised: open the chart's hands, check or fold the rest.
            if OPEN_RANGE.contains(&hand) {
                kit::raise_to(view, open_to)
            } else {
                kit::check_or_fold(view)
            }
        } else if raises == 1 {
            // One raise: re-raise the best hands, sometimes bluff, call the middle, fold the rest.
            if THREE_BET_RANGE.contains(&hand) {
                kit::raise_to(view, reraise_to)
            } else if THREE_BET_BLUFFS.contains(&hand) {
                // Mixed: re-raise half the time so a re-raise isn't always a big hand.
                if self.mix(0.5) {
                    kit::raise_to(view, reraise_to)
                } else {
                    kit::check_or_call(view)
                }
            } else if CALL_RANGE.contains(&hand) {
                kit::check_or_call(view)
            } else {
                kit::check_or_fold(view)
            }
        } else if THREE_BET_RANGE.contains(&hand) {
            // Two or more raises: only the best hands call.
            kit::check_or_call(view)
        } else {
            kit::check_or_fold(view)
        };

        let did = kit::describe(action);
        notes.push(format!("{hand_name}, {raises} raises: {did}"));
        action
    }

    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // Two sizes, picked by hand type:
        //
        // 1. Rate the hand with kit::made_hand(view).
        // 2. Very strong: bet big_bet. Medium: bet small_bet or check.
        // 3. Weak: bet small_bet when self.mix(self.bluff_frequency), else check or fold.
        // 4. Facing a bet: call if kit::pot_odds(view) is low enough for the hand.
        //
        // Placeholder until written:
        kit::check_or_call(view)
    }
}

impl Bot for GtoLite {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }
}
