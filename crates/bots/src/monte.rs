//! MONTE.
//!
//! The name suggests Monte Carlo simulation: estimate hand strength by dealing out many random
//! opponent hands and boards, then compare it with the pot odds.
//!
//! # Design
//!
//! - **Idea:** one rule on every street, preflop included: simulate run-outs to get its
//!   share of the pot, value checking, betting and calling in chips, and take the best.
//!   Opponents get random hands only when nothing says otherwise: after the flop,
//!   players who called a preflop raise hold `PLAYED_RANGE`, a bettor `BETTOR_RANGE`,
//!   a re-raiser `STRONG_RANGE`. Before the flop it counts only the players likely to
//!   play (`kit::likely_preflop_opponents`, at least two), and facing just the blinds
//!   it compares raising with calling or folding, since it can't check.
//! - **Reads from `PlayerView`:** hole cards, board, pot, amount to call, raises this
//!   street, every seat's status, and the hand's action history.
//! - **Remembers between hands (`observe`):** nothing.
//! - **Parameters to tune:** `samples` (1000), `bet_fraction` (0.8), `assumed_fold`
//!   (0.2), `margin` (0.05), and the three range lists.
//! - **Expected result:** +731.7 BB/100 against `check_call` (5 × 5,000 heads-up hands).
//!   2nd at the 8-bot table (+5.7 BB/100 over 50 seeds, far behind the trained CFR-7;
//!   it plays 46% of hands and raises 43%, and the tight bots fold too often to it).
//!   Heads-up the trained CFR-7 beats it by +35.3 (it was level with the original).

use engine::state::{Action, PlayerStatus, Street};
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::{kit, Bot};

/// Hands assumed for opponents still in after the flop when someone raised before it:
/// whoever calls a raise holds something worth playing.
#[rustfmt::skip]
const PLAYED_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55", "44", "33", "22",
    "AKs", "AQs", "AJs", "ATs", "A9s", "A8s", "A5s", "A4s", "KQs", "KJs", "KTs", "QJs", "QTs",
    "JTs", "J9s", "T9s", "98s", "87s", "76s", "65s",
    "AKo", "AQo", "AJo", "ATo", "KQo", "KJo", "QJo",
];
/// Hands assumed for an opponent who has bet or raised this street.
#[rustfmt::skip]
const BETTOR_RANGE: &[&str] = &[
    "AA", "KK", "QQ", "JJ", "TT", "99", "88", "77", "66", "55",
    "AKs", "AQs", "AJs", "ATs", "AKo", "AQo", "AJo", "ATo", "KQs", "KJs", "KQo",
];
/// Hands assumed after a re-raise.
const STRONG_RANGE: &[&str] = &["AA", "KK", "QQ", "JJ", "TT", "AKs", "AKo", "AQs"];

pub struct Monte {
    rng: StdRng,       // seeded per seat by the runner; use it for all randomness
    samples: u32,      // run-outs per equity estimate (more = steadier, slower)
    bet_fraction: f64, // bet size, as a fraction of the pot (the site's MONTE bets 80%)
    assumed_fold: f64, // how often a bet is assumed to make the opponent fold (site: 20%)
    margin: f64,       // equity needed above the pot odds before calling
}

impl Monte {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            samples: 1000,
            bet_fraction: 0.80,
            assumed_fold: 0.20,
            margin: 0.05,
        }
    }
}

impl Monte {
    /// Expected chips won by betting `bet_fraction` of the pot, when nobody has bet.
    fn bet_value(&self, view: &PlayerView, equity: f64) -> f64 {
        // Expected chips won by betting bet_fraction of the pot: they fold assumed_fold of
        // the time (you win the pot), otherwise they call and you win equity of a bigger pot.
        let pot = view.pot as f64;
        let bet = self.bet_fraction * pot;
        let if_they_fold = self.assumed_fold * pot;
        let if_they_call = (1.0 - self.assumed_fold) * (equity * (pot + 2.0 * bet) - bet);
        if_they_fold + if_they_call
    }

    /// Expected chips won by calling a bet, compared with folding (worth 0): your share
    /// of the bigger pot, minus what the call costs.
    fn call_value(&self, view: &PlayerView, equity: f64) -> f64 {
        equity * (view.pot as f64 + view.to_call as f64) - view.to_call as f64
    }
}

impl Monte {
    /// The hands to deal opponents in the simulation. Random hands flatter MONTE's own:
    /// players who stay in, and above all players who bet, hold better than random.
    fn likely_range(view: &PlayerView) -> (&'static str, Option<&'static [&'static str]>) {
        let raises = kit::raises_this_street(view);
        let bettor_in = kit::actions_this_street(view).any(|a| {
            a.seat != view.seat
                && matches!(a.action, Action::Raise { .. })
                && matches!(
                    view.seats[a.seat].status,
                    PlayerStatus::Active | PlayerStatus::AllIn
                )
        });
        if raises >= 2 && bettor_in {
            ("strong hands", Some(STRONG_RANGE))
        } else if raises >= 1 && bettor_in {
            ("betting hands", Some(BETTOR_RANGE))
        } else if !view.board.is_empty()
            && view
                .history
                .iter()
                .any(|a| a.street == Street::Preflop && matches!(a.action, Action::Raise { .. }))
        {
            ("played hands", Some(PLAYED_RANGE))
        } else {
            ("random hands", None)
        }
    }
}

impl Bot for Monte {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // The same rule on every street, preflop included: estimate equity, value each
        // option in chips, take the best.

        // Equity against random hands: what share of the pot it wins on average. Before
        // the flop, only against the players likely to play (most of the table folds),
        // but at least two even after a raise: its random-hand guess flatters weak hands.
        let opponents = if view.board.is_empty() {
            kit::likely_preflop_opponents(view)
        } else {
            kit::players_in_hand(view) - 1
        };
        let (range_name, range) = Self::likely_range(view);
        let equity = match range {
            Some(range) => {
                kit::equity_vs_range(view, opponents, range, self.samples, &mut self.rng)
            }
            None => kit::equity_vs_random(view, opponents, self.samples, &mut self.rng),
        };

        // What each option is worth, in chips.
        let check = equity * view.pot as f64; // nobody has bet: see the next card free
        let bet = self.bet_value(view, equity); // nobody has bet: bet 80% of the pot
        let call = self.call_value(view, equity); // facing a bet: call (folding is worth 0)
        let pot_odds = kit::pot_odds(view);

        // Before the flop with nobody raised, the big blind isn't a real bet: it can
        // open-raise like any first bet instead of only limping.
        let unopened = view.board.is_empty() && kit::raises_this_street(view) == 0;

        // What it gets by not betting: a free card, or else the better of calling and
        // folding (facing the big blind it can't check).
        let passive = if view.to_call == 0 {
            check
        } else {
            call.max(0.0)
        };

        let action = if (view.to_call == 0 || unopened) && bet > passive {
            // Nobody has bet: bet when that's worth more than the passive option.
            kit::raise_pot_fraction(view, self.bet_fraction)
        } else if view.to_call == 0 {
            kit::check_or_call(view)
        } else if call > 0.0 && equity > pot_odds + self.margin {
            // Facing a bet: call when it makes money, with a margin for the guesswork in
            // the opponents' ranges.
            kit::check_or_call(view)
        } else {
            kit::check_or_fold(view)
        };

        let did = kit::describe(action);
        notes.push(format!(
            "equity {equity:.2} vs {range_name}, pot odds {pot_odds:.2}: {did}"
        ));
        action
    }
}
