//! CFR-7.
//!
//! The name suggests counterfactual regret minimisation: a strategy trained offline by
//! self-play, usually on a simplified ("abstracted") version of the game, then
//! looked up at the table.
//!
//! # Design
//!
//! - **Idea:** MONTE's chip maths with CFR's way of choosing. Every decision: equity
//!   against the hands opponents likely hold (any two cards; `RAISER_RANGE` once an
//!   opponent still in has raised; `RERAISER_RANGE` after a re-raise this street), then
//!   the chips each of fold, call and bet is worth, then a mixed choice by regret
//!   matching: each option picked in proportion to how much better than average it is,
//!   never one worth less than folding. After two raises on a street it raises again
//!   only with `war_equity` (55%) or better.
//!   The assumed fold chance halves with every raise already made this street.
//!   A full CFR bot would train its strategy offline by self-play; this is the basic
//!   version the reference site's duel trace shows.
//! - **Reads from `PlayerView`:** hole cards, board, pot, amount to call, raises this
//!   street, every seat's status, and the hand's action history.
//! - **Remembers between hands (`observe`):** nothing.
//! - **Parameters to tune:** `samples` (500), `bet_fraction` (0.66), `assumed_fold`
//!   (0.30, halved per raise), `war_equity` (0.55), and the two range lists.
//! - **Expected result:** +211.1 BB/100 against `check_call` (5 × 5,000 heads-up hands).
//!   7th at the 8-bot table (-18.1 BB/100 ± 5.1 over 50 seeds), last at MY-BOT's (-42.4):
//!   it takes its range guesses at face value, so it pays off better hands. The
//!   raising-war limit helped a little (-22.0 to -17.1 over 20 seeds); a margin on
//!   calls, tighter opens and wider ranges after the flop all did worse. An
//!   offline-trained strategy is the real next step.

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

/// Hands assumed once there's been a re-raise this street (raises on raises are
/// rarely bluffs): big pairs and big aces.
const RERAISER_RANGE: &[&str] = &["AA", "KK", "QQ", "JJ", "TT", "AKs", "AKo", "AQs"];

pub struct Cfr7 {
    rng: StdRng,       // seeded per seat by the runner; use it for all randomness
    samples: u32,      // run-outs per equity estimate
    bet_fraction: f64, // bet size, as a fraction of the pot (the site's CFR-7 bets 66%)
    assumed_fold: f64, // how often a bet is assumed to make the opponent fold (site: 30%)
    war_equity: f64,   // equity needed to raise again after two raises this street
}

impl Cfr7 {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            samples: 500,
            bet_fraction: 0.66,
            assumed_fold: 0.30,
            war_equity: 0.55,
        }
    }
}

impl Cfr7 {
    /// Your share of the pot against the hands opponents are *likely* to hold, with a
    /// label for the note. After a re-raise this street their hands come from
    /// `RERAISER_RANGE`; when an opponent still in has raised, from `RAISER_RANGE`;
    /// otherwise any two cards (as MONTE assumes).
    fn range_equity(&mut self, view: &PlayerView) -> (f64, &'static str) {
        // Before the flop, only the players likely to play (most of the table folds).
        let opponents = if view.board.is_empty() {
            kit::likely_preflop_opponents(view)
        } else {
            kit::players_in_hand(view) - 1
        };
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

        // A re-raise this street narrows it further.
        let range = if kit::raises_this_street(view) >= 2 {
            Some(("re-raiser's range", RERAISER_RANGE))
        } else if raised {
            Some(("raiser's range", RAISER_RANGE))
        } else {
            None
        };

        match range {
            Some((label, hands)) => {
                let equity =
                    kit::equity_vs_range(view, opponents, hands, self.samples, &mut self.rng);
                (equity, label)
            }
            None => {
                let equity = kit::equity_vs_random(view, opponents, self.samples, &mut self.rng);
                (equity, "random hands")
            }
        }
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
        //
        // Each raise already made this street halves the fold chance: players who
        // raise, or re-raise, rarely fold to another raise.
        let raises = kit::raises_this_street(view) as i32;
        let fold_chance = self.assumed_fold * 0.5_f64.powi(raises);
        let bet = self.bet_fraction * pot;
        let cost = to_call + bet;
        let if_they_fold = fold_chance * pot;
        let if_they_call = (1.0 - fold_chance) * (equity * (pot + to_call + 2.0 * bet) - cost);
        let raise = if_they_fold + if_they_call;

        [fold, call, raise]
    }

    /// Mixed play, the CFR idea ("regret matching"): rather than always taking the best
    /// choice, pick each with probability in proportion to how much better it is than
    /// the average. Returns 0 (fold), 1 (call or check) or 2 (bet or raise).
    fn choose_mixed(&mut self, values: [f64; 3]) -> usize {
        let average = values.iter().sum::<f64>() / 3.0;
        // How much better than average each choice is; worse than average counts as 0,
        // and so does anything worth less than folding (values[0]): above average can
        // still mean losing chips.
        let weights = values.map(|v| {
            if v < values[0] {
                0.0
            } else {
                (v - average).max(0.0)
            }
        });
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
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // The same three steps on every street, preflop included:
        // equity against likely hands → chips each choice is worth → mixed choice.
        //
        // A full CFR bot trains a strategy offline by self-play and looks it up here;
        // that's a separate program. This equity-and-regret-matching version is what
        // the reference site's duel trace shows.
        let (equity, against) = self.range_equity(view);
        let mut values = self.action_values(view, equity);
        // Raising wars: after two raises this street, raise again only with a hand that's
        // usually ahead; re-raisers rarely fold and the pot grows fast.
        if kit::raises_this_street(view) >= 2 && equity < self.war_equity {
            values[2] = values[0].min(values[1]) - 1.0; // never chosen: worth less than folding
        }
        let choice = self.choose_mixed(values);

        let action = match choice {
            0 => kit::check_or_fold(view),
            1 => kit::check_or_call(view),
            _ => kit::raise_pot_fraction(view, self.bet_fraction),
        };

        let [fold, call, bet] = values;
        let did = kit::describe(action);
        notes.push(format!(
            "equity {equity:.2} vs {against}; fold {fold:.0}, call {call:.0}, bet {bet:.0}: {did}"
        ));
        action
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

        // Never picks a choice that loses chips against folding, even above average:
        // average -18.3, call is above it but worth less than folding's 0.
        assert!((0..100).all(|_| bot.choose_mixed([0.0, -5.0, -50.0]) == 0));
    }
}
