//! GTO-LITE.
//!
//! The name suggests a simplified game-theory-optimal strategy: fixed preflop range charts,
//! a few standard bet sizes, and mixed (randomised) choices in close spots.
//!
//! # Design
//!
//! - **Idea:** Plays from fixed charts with mixed choices. Preflop it opens `OPEN_RANGE`,
//!   and facing one raise re-raises `THREE_BET_RANGE`, re-raises `THREE_BET_BLUFFS` half
//!   the time (calling otherwise), calls `CALL_RANGE` (plus `BB_DEFEND` from the big blind
//!   against raises up to `bb_defend_max_bb`) and folds the rest; facing two or
//!   more raises only `THREE_BET_RANGE` calls. Postflop it uses two bet sizes by strength:
//!   strong hands bet big and sometimes raise, medium hands sometimes bet small and call
//!   cheap bets, weak hands sometimes bluff small and fold to bets.
//! - **Reads from `PlayerView`:** hole cards, board, pot, amount to call, current bet and
//!   the raises made this street.
//! - **Remembers between hands (`observe`):** nothing; every hand is played on its own.
//! - **Parameters to tune:** the five hand lists, `open_size_bb` (2.5), the 3× re-raise,
//!   `bb_defend_max_bb` (3),
//!   `small_bet` (0.33), `big_bet` (0.75), `bluff_frequency` (0.3), and the mix rates
//!   (0.5 bluff re-raise, 0.3 strong raise, 0.5 medium bet, 0.3 medium call limit).
//! - **Expected result:** +189.1 BB/100 against `check_call` (5,000 heads-up hands). With
//!   Last at the 8-bot table (-22.6 BB/100 over 50 seeds): its bluffs lose to RIVERRAT,
//!   which calls, and its strong hands pay off RIVERRAT's raises. Defending the big
//!   blind was about even for it (-14.9 to -14.3 over 20 seeds); bluffing only heads-up
//!   or only with draws, and folding top pair to big bets, all did worse.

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
/// Also called from the big blind against one small raise: the blind already in makes
/// the price good, and charts defend the big blind widely.
#[rustfmt::skip]
const BB_DEFEND: &[&str] = &[
    "A9s", "A8s", "A7s", "A6s", "A3s", "A2s", "ATs", "KTs", "K9s", "QTs", "Q9s", "J9s",
    "T8s", "87s", "76s", "65s", "54s", "AJo", "ATo", "A9o", "KQo", "KJo", "KTo", "QJo",
    "QTo", "JTo",
];
/// Hands to re-raise (3-bet) with every time; also the only hands that call a re-raise.
const THREE_BET_RANGE: &[&str] = &["AA", "KK", "QQ", "AKs", "AKo"];
/// Bluff re-raises: re-raised half the time (mix), called otherwise.
const THREE_BET_BLUFFS: &[&str] = &["A5s", "A4s"];

pub struct GtoLite {
    rng: StdRng,           // seeded per seat by the runner; use it for all randomness
    open_size_bb: f64,     // preflop open size, in big blinds
    small_bet: f64,        // small postflop bet, as a fraction of the pot
    big_bet: f64,          // big postflop bet, as a fraction of the pot
    bluff_frequency: f64,  // share of weak hands that bet anyway
    bb_defend_max_bb: f64, // the big blind defends BB_DEFEND against raises up to this
}

impl GtoLite {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            open_size_bb: 2.5,
            small_bet: 0.33,
            big_bet: 0.75,
            bluff_frequency: 0.3,
            bb_defend_max_bb: 3.0,
        }
    }
}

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
            } else if CALL_RANGE.contains(&hand)
                || (kit::in_big_blind(view)
                    && view.current_bet as f64 <= self.bb_defend_max_bb * view.blinds.big as f64
                    && BB_DEFEND.contains(&hand))
            {
                // Call the middle; the big blind also defends more against a small raise.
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
        // Two bet sizes, picked by hand strength, with mixed (random) choices.
        let nobody_bet = view.to_call == 0;

        let action = match kit::strength(view) {
            kit::Strength::Strong => {
                // Strong: bet big for value; facing a bet, raise 30% of the time, else call.
                if nobody_bet {
                    kit::raise_pot_fraction(view, self.big_bet)
                } else {
                    if self.mix(0.3) {
                        kit::raise_pot_fraction(view, self.big_bet)
                    } else {
                        kit::check_or_call(view)
                    }
                }
            }
            kit::Strength::Medium => {
                // Medium: bet small half the time, else check; call only cheap bets.
                if nobody_bet {
                    if self.mix(0.5) {
                        kit::raise_pot_fraction(view, self.small_bet)
                    } else {
                        kit::check_or_call(view)
                    }
                } else {
                    let pot_odds = kit::pot_odds(view);
                    if pot_odds <= 0.3 {
                        kit::check_or_call(view)
                    } else {
                        kit::check_or_fold(view)
                    }
                }
            }
            kit::Strength::Weak => {
                // Weak: bluff small bluff_frequency of the time, else check; fold to a bet.
                if nobody_bet {
                    if self.mix(self.bluff_frequency) {
                        kit::raise_pot_fraction(view, self.small_bet)
                    } else {
                        kit::check_or_fold(view)
                    }
                } else {
                    kit::check_or_fold(view)
                }
            }
        };

        let did = kit::describe(action);
        notes.push(format!("postflop: {did}"));
        action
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
