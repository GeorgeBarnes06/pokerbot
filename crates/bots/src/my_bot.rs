//! MY-BOT.
//!
//! Your own bot, built to beat the other eight. Rename it any time: the file, the struct,
//! and its entry in `lib.rs` (`CHALLENGERS` and `create`).
//!
//! # Design
//!
//! Fill this in before writing the strategy. Questions to answer in each line:
//!
//! - **Idea:** What's its edge over the field? Which bots' ideas does it borrow (FOLDBOT's
//!   discipline, BAYES's opponent tracking, CFR-7's range equity, NASH's balance), and
//!   what does it do that none of them do?
//! - **Preflop:** Which hands does it play, and does that change with position, stack
//!   size, or who raised?
//! - **Postflop:** How does it judge its hand (`kit::strength`, `kit::equity_vs_range`,
//!   draws)? When does it bet, call, raise, bluff, fold? What sizes?
//! - **Reads from `PlayerView`:**
//! - **Remembers between hands (`observe`):** anything about opponents, or nothing?
//! - **Parameters to tune:**
//! - **Expected result:** BB/100 at the 8-bot table (`configs/my_bot.json --seeds 5`),
//!   and heads-up against each bot.

use engine::log::HandLog;
use engine::state::Action;
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::{kit, Bot};

pub struct MyBot {
    #[allow(dead_code)] // remove once the strategy uses randomness
    rng: StdRng, // seeded per seat by the runner; use it for all randomness
}

impl MyBot {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
        }
    }
}

#[allow(clippy::ptr_arg)] // remove once preflop and postflop push notes
impl MyBot {
    fn preflop(&mut self, view: &PlayerView, _notes: &mut Vec<String>) -> Action {
        // Placeholder until written: plays like check_call.
        kit::check_or_call(view)
    }

    fn postflop(&mut self, view: &PlayerView, _notes: &mut Vec<String>) -> Action {
        // Placeholder until written: plays like check_call.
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
        // Called after every hand. Learn about opponents here, or leave it empty.
    }
}
