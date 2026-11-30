//! BAYES.
//!
//! The name suggests opponent modelling: update beliefs about each opponent's tendencies from
//! every hand seen (`observe`), and adjust to exploit them.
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

use std::collections::HashMap;

use engine::log::HandLog;
use engine::state::{Action, PlayerStatus, Street};
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::{kit, Bot};

/// What BAYES has seen one opponent do, counted in `observe`.
#[allow(dead_code)] // remove once the strategy reads every field
#[derive(Clone, Debug, Default)]
struct OpponentStats {
    hands: u32,          // hands this opponent was dealt in
    played_preflop: u32, // hands they put chips in voluntarily (called or raised)
    raised_preflop: u32, // hands they raised preflop
    faced_bet: u32,      // times they faced a bet after the flop
    folded_to_bet: u32,  // ...and folded
}

#[allow(dead_code)] // remove once the strategy uses every field
pub struct Bayes {
    rng: StdRng,                               // seeded per seat by the runner
    seat: Option<usize>,                       // own seat, learned in decide
    opponents: HashMap<String, OpponentStats>, // by player name (stable across hands)
    prior_strength: f64,                       // pretend hands seen before any data
    prior_fold_rate: f64,                      // assumed fold-to-bet rate with no data
    open_size_bb: f64,                         // preflop open size, in big blinds
    bet_fraction: f64,                         // postflop bet size, as a fraction of the pot
}

impl Bayes {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            seat: None,
            opponents: HashMap::new(),
            prior_strength: 10.0,
            prior_fold_rate: 0.4,
            open_size_bb: 2.5,
            bet_fraction: 0.66,
        }
    }
}

#[allow(dead_code, unused_variables, clippy::ptr_arg)] // remove once decide calls these and notes is used
impl Bayes {
    /// Belief about how often `name` folds to a bet after the flop.
    ///
    /// Starts at the prior (`prior_fold_rate`, worth `prior_strength` pretend bets) and
    /// moves towards what's actually been seen as data comes in:
    /// `(folded_to_bet + prior_fold_rate × prior_strength) / (faced_bet + prior_strength)`.
    fn fold_rate(&self, name: &str) -> f64 {
        let Some(stats) = self.opponents.get(name) else {
            return self.prior_fold_rate; // never seen them: use the guess
        };
        let folds = stats.folded_to_bet as f64 + self.prior_fold_rate * self.prior_strength;
        let bets = stats.faced_bet as f64 + self.prior_strength;
        folds / bets
    }

    /// The opponent to adjust to: the last opponent to bet or raise this hand, or
    /// otherwise the only opponent still in it. `None` when there's no clear one.
    fn main_opponent<'a>(&self, view: &'a PlayerView) -> Option<&'a str> {
        // Opponents still in the hand (not folded or busted).
        let still_in = |seat: usize| {
            view.seats.iter().find(|s| {
                s.seat == seat
                    && s.seat != view.seat
                    && matches!(s.status, PlayerStatus::Active | PlayerStatus::AllIn)
            })
        };

        // 1. The latest bet or raise by an opponent who's still in.
        let last_raiser = view
            .history
            .iter()
            .rev() // newest first
            .filter(|a| matches!(a.action, Action::Raise { .. }))
            .find_map(|a| still_in(a.seat));
        if let Some(opponent) = last_raiser {
            return Some(opponent.name.as_str());
        }

        // 2. Nobody has raised: the only opponent left, if there's just one.
        let mut left = view.seats.iter().filter_map(|s| still_in(s.seat));
        match (left.next(), left.next()) {
            (Some(only), None) => Some(only.name.as_str()),
            _ => None, // 3. several opponents and no raiser: no clear one
        }
    }

    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // A solid default range (like FOLDBOT's lists), adjusted per opponent:
        // - against someone who plays lots of hands (played_preflop / hands high), play
        //   more and raise for value;
        // - against someone who raises rarely, respect their raises and fold more.
        //
        // Placeholder until written:
        kit::check_or_call(view)
    }

    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // 1. opponent = self.main_opponent(view); belief = self.fold_rate(name).
        // 2. Bluff more against opponents who fold a lot, never against ones who don't.
        // 3. Bet strong hands for value; bigger against opponents who call too much.
        // 4. Note the belief: e.g. "MONTE folds 62% to bets, bluff".
        //
        // Placeholder until written:
        kit::check_or_call(view)
    }
}

impl Bot for Bayes {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        self.seat = Some(view.seat);
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }

    fn observe(&mut self, log: &HandLog) {
        // Update every opponent's counts from this hand. Two passes over the actions:
        // preflop (per player), then after the flop (in order, tracking bets).

        // Preflop: dealt in, played (called or raised), raised. Blinds are posted, not
        // actions, so they don't count as playing a hand.
        for player in &log.seats {
            if Some(player.seat) == self.seat {
                continue; // skip yourself
            }
            let stats = self.opponents.entry(player.name.clone()).or_default();
            stats.hands += 1;

            // Did they call or raise preflop? Flags so each counts once per hand.
            let mut played = false;
            let mut raised = false;
            for action in &log.actions {
                if action.seat != player.seat || action.street != Street::Preflop {
                    continue; // not this player's preflop action: skip it
                }
                match action.action {
                    Action::Call => played = true,
                    Action::Raise { .. } => {
                        played = true;
                        raised = true;
                    }
                    _ => {} // Fold or Check: nothing to count
                }
            }
            if played {
                stats.played_preflop += 1;
            }
            if raised {
                stats.raised_preflop += 1;
            }
        }

        // After the flop: count who faced a bet, and who folded to it.
        let mut street = Street::Preflop; // which street we're on
        let mut bet_seen = false; // has anyone bet on this street yet?

        for action in &log.actions {
            // New street: reset, nobody has bet yet.
            if action.street != street {
                street = action.street;
                bet_seen = false;
            }
            // Preflop is counted in the loop above.
            if action.street == Street::Preflop {
                continue;
            }
            // An opponent (not you) acting into a bet.
            if bet_seen && Some(action.seat) != self.seat {
                let Some(player) = log.seats.iter().find(|p| p.seat == action.seat) else {
                    continue;
                };
                let stats = self.opponents.entry(player.name.clone()).or_default();
                stats.faced_bet += 1;
                if matches!(action.action, Action::Fold) {
                    stats.folded_to_bet += 1;
                }
            }
            // A bet or raise: everyone acting after this faces a bet.
            if matches!(action.action, Action::Raise { .. }) {
                bet_seen = true;
            }
        }
    }
}
