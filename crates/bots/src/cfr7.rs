//! CFR-7.
//!
//! The name suggests counterfactual regret minimisation: a strategy trained offline by
//! self-play, usually on a simplified ("abstracted") version of the game, then
//! looked up at the table.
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

use engine::state::{Action, PlayerStatus};
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::{kit, Bot};

/// Hands an opponent who has raised this hand is assumed to hold (about 20% of
/// deals): pairs, big aces, big suited cards and suited connectors.
#[rustfmt::skip]
const RAISER_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AKs", "AQs", "AJs", "ATs", "A9s", "A5s", "A4s", "AKo", "AQo", "AJo", "ATo",
    "KQs", "KJs", "KTs", "KQo", "KJo", "QJs", "QTs", "QJo", "JTs", "T9s", "98s", "87s",
];

#[allow(dead_code)] // remove once the strategy uses every field
pub struct Cfr7 {
    rng: StdRng,       // seeded per seat by the runner; use it for all randomness
    samples: u32,      // run-outs per equity estimate
    bet_fraction: f64, // bet size, as a fraction of the pot (the site's CFR-7 bets 66%)
    assumed_fold: f64, // how often a bet is assumed to make the opponent fold (site: 30%)
}

impl Cfr7 {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            samples: 500,
            bet_fraction: 0.66,
            assumed_fold: 0.30,
        }
    }
}

#[allow(dead_code, unused_variables, clippy::ptr_arg)] // remove once decide calls these
impl Cfr7 {
    /// Your share of the pot against the hands opponents are *likely* to hold. When an
    /// opponent still in the hand has raised, they rarely hold junk, so their hands
    /// come from `RAISER_RANGE`; otherwise any two cards (as MONTE assumes).
    fn range_equity(&mut self, view: &PlayerView) -> (f64, bool) {
        let opponents = kit::players_in_hand(view) - 1;
        let still_in = |seat: usize| {
            view.seats.iter().any(|s| {
                s.seat == seat
                    && s.seat != view.seat
                    && matches!(s.status, PlayerStatus::Active | PlayerStatus::AllIn)
            })
        };
        let raised = view
            .history
            .iter()
            .any(|a| matches!(a.action, Action::Raise { .. }) && still_in(a.seat));

        let equity = if raised {
            kit::equity_vs_range(view, opponents, RAISER_RANGE, self.samples, &mut self.rng)
        } else {
            kit::equity_vs_random(view, opponents, self.samples, &mut self.rng)
        };
        (equity, raised)
    }

    /// Expected chips won by each choice, as `[fold, call or check, bet or raise]`,
    /// counted from now (chips already in the pot are gone either way).
    fn action_values(&self, view: &PlayerView, equity: f64) -> [f64; 3] {
        let pot = view.pot as f64;
        let to_call = view.to_call as f64;

        // Fold: nothing more won or lost.
        let fold = 0.0;

        // Call (or check when to_call is 0): your share of the bigger pot, minus the call.
        let call = equity * (pot + to_call) - to_call;

        // Bet (or raise) bet_fraction of the pot on top of any call: they fold
        // assumed_fold of the time (you win the pot), otherwise they call and you win
        // your share of a pot grown by the call and two bets. With nothing to call this
        // is MONTE's bet value.
        let bet = self.bet_fraction * pot;
        let cost = to_call + bet;
        let if_they_fold = self.assumed_fold * pot;
        let if_they_call =
            (1.0 - self.assumed_fold) * (equity * (pot + to_call + 2.0 * bet) - cost);
        let raise = if_they_fold + if_they_call;

        [fold, call, raise]
    }

    /// Mixed play, the CFR idea ("regret matching"): rather than always taking the best
    /// choice, pick each with probability in proportion to how much better it is than
    /// the average. Returns 0 (fold), 1 (call or check) or 2 (bet or raise).
    fn choose_mixed(&mut self, values: [f64; 3]) -> usize {
        let average = values.iter().sum::<f64>() / 3.0;
        // How much better than average each choice is; worse than average counts as 0.
        let weights = values.map(|v| (v - average).max(0.0));
        let total: f64 = weights.iter().sum();

        // All three equal: nothing to mix, so take any (the highest index).
        if total <= 0.0 {
            return (0..3)
                .max_by(|&a, &b| values[a].total_cmp(&values[b]))
                .unwrap_or(1);
        }

        // Spin a wheel where each choice's slice is its weight.
        let mut spin = self.rng.gen_range(0.0..total);
        for (choice, weight) in weights.iter().enumerate() {
            if spin < *weight {
                return choice;
            }
            spin -= weight;
        }
        2 // only reached through rounding: the last choice
    }
}

impl Bot for Cfr7 {
    fn decide(&mut self, view: &PlayerView, _notes: &mut Vec<String>) -> Action {
        // 1. equity = self.range_equity(view)
        // 2. values = self.action_values(view, equity)
        // 3. choice = self.choose_mixed(values)
        // 4. 0 → kit::check_or_fold, 1 → kit::check_or_call,
        //    2 → kit::raise_pot_fraction(view, self.bet_fraction)
        // 5. Note: equity, the three values and the choice, then kit::describe(action).
        //
        // A full CFR bot trains a strategy offline by self-play and looks it up here.
        // That's a separate program; this equity-and-mixing version is what the site's
        // duel trace shows.
        //
        // Placeholder until written:
        kit::check_or_call(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_mixed_follows_how_much_better_each_choice_is() {
        let mut bot = Cfr7::new(1);

        // Bet far ahead: average 46.7, only bet is above it, so always bet.
        assert!((0..100).all(|_| bot.choose_mixed([0.0, 40.0, 100.0]) == 2));

        // Call and bet close: weights 26.7 and 36.7, so about 42% call, 58% bet.
        let bets = (0..10_000)
            .filter(|_| bot.choose_mixed([0.0, 90.0, 100.0]) == 2)
            .count();
        assert!((5_400..6_200).contains(&bets), "bets: {bets}");

        // Never picks a choice worse than average.
        assert!((0..100).all(|_| bot.choose_mixed([0.0, 90.0, 100.0]) != 0));
    }
}
