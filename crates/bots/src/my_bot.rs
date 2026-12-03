//! MY-BOT.
//!
//! Your own bot, built to beat the other eight. Rename it any time: the file, the struct,
//! and its entry in `lib.rs` (`CHALLENGERS` and `create`).
//!
//! # Design
//!
//! - **Idea:** Tight-aggressive like GTO-LITE (the only bot in that corner of the style
//!   map, and the most reliable winner), plus two things none of the eight use: position
//!   (more hands from the button and cutoff, fewer under the gun) and, later, reads on
//!   each opponent (BAYES-style counts). It raises or folds and rarely just calls.
//! - **Preflop:** opens a range that widens with position: `EARLY_OPEN` (~12% of hands)
//!   under the gun, plus `MIDDLE_EXTRA` (~20%) in the middle, plus `LATE_EXTRA` (~33%)
//!   on the cutoff, button and small blind. Open size 2.5 BB plus 1 BB per limper.
//!   Facing one raise: re-raises `VALUE_3BET`, re-raises `BLUFF_3BET` half the time from
//!   late position or the blinds, calls `CALL_RAISE`, folds the rest. Facing a re-raise:
//!   AA and KK raise again, QQ and AK call, everything else folds.
//! - **Postflop:** (step 2) equity against the raiser's likely range with
//!   `kit::equity_vs_range`; one bet size (⅔ pot) for value and bluffs, so the size gives
//!   nothing away; draws are the bluffs; call when equity beats the pot odds.
//! - **Reads from `PlayerView`:** hole cards, board, position from the button, blinds,
//!   pot, amount to call, current bet, the hand's action history and who is still in.
//! - **Remembers between hands (`observe`):** (step 3) per opponent: hands played,
//!   preflop raises, bets faced after the flop and folds to them, with priors so a few
//!   hands don't swing it. Bluff players who fold a lot, bet bigger into players who
//!   call a lot, and fold more to raises from very tight players.
//! - **Parameters to tune:** the five hand lists, `open_size_bb` (2.5), `reraise_multiple`
//!   (3), `bluff_3bet_rate` (0.5).
//! - **Expected result:** above GTO-LITE at the 8-bot table (`configs/my_bot.json
//!   --seeds 5`), and positive heads-up against every bot.

use engine::log::HandLog;
use engine::state::{Action, PlayerStatus};
use engine::view::PlayerView;
use rand::rngs::StdRng;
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
/// Called against one raise.
#[rustfmt::skip]
const CALL_RAISE: &[&str] = &[
    "JJ", "TT", "99", "88", "77", "66",
    "AQs", "AJs", "ATs", "KQs", "KJs", "QJs", "JTs", "T9s",
    "AQo",
];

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

    // Preflop sizes and mixes
    open_size_bb: f64,     // open raise, in big blinds, before limpers
    reraise_multiple: f64, // re-raise size, as a multiple of the raise faced
    bluff_3bet_rate: f64,  // share of BLUFF_3BET hands re-raised (else folded)
}

impl MyBot {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            open_size_bb: 2.5,
            reraise_multiple: 3.0,
            bluff_3bet_rate: 0.5,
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
                let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64;
                let can_bluff = matches!(
                    position,
                    Position::Late | Position::SmallBlind | Position::BigBlind
                );
                let bluff =
                    can_bluff && BLUFF_3BET.contains(&hand) && self.mix(self.bluff_3bet_rate);
                if VALUE_3BET.contains(&hand) || bluff {
                    kit::raise_to(view, reraise_to)
                } else if CALL_RAISE.contains(&hand) {
                    kit::check_or_call(view)
                } else {
                    kit::check_or_fold(view)
                }
            }
            // A re-raise or more: only the very top keeps going.
            _ => match hand {
                "AA" | "KK" => {
                    let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64;
                    kit::raise_to(view, reraise_to)
                }
                "QQ" | "AKs" | "AKo" => kit::check_or_call(view),
                _ => kit::check_or_fold(view),
            },
        };

        notes.push(format!(
            "{hand_name} from {}, {raises} raises: {}",
            position.name(),
            kit::describe(action)
        ));
        action
    }

    #[allow(clippy::ptr_arg)] // remove once postflop pushes notes
    fn postflop(&mut self, view: &PlayerView, _notes: &mut Vec<String>) -> Action {
        // Placeholder until step 2: plays like check_call.
        kit::check_or_call(view)
    }
}

impl Bot for MyBot {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }

    fn observe(&mut self, _log: &HandLog) {
        // Step 3: learn about opponents here.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
