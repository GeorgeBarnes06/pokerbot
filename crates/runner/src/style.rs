//! How each bot plays, counted from the hand logs: how many hands it enters, how often
//! it raises, how it acts after the flop. Plain counts, so matches and benchmark runs
//! add up; the viewer turns them into percentages.

use std::ops::AddAssign;

use engine::log::HandLog;
use engine::state::{Action, Street};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleCounts {
    /// Hands dealt in.
    pub hands: u64,
    /// Hands where it put chips in before the flop by choice (called or raised; blinds don't count).
    pub voluntary: u64,
    /// Hands where it raised before the flop.
    pub preflop_raise: u64,
    /// Hands where it was still in when the flop came.
    pub saw_flop: u64,
    /// Of those, hands it took to a showdown.
    pub showdown: u64,
    /// Actions after the flop, and how many were bets or raises.
    pub postflop_actions: u64,
    pub postflop_aggressive: u64,
    /// Decisions after the flop with a bet to face, and how many were folds.
    pub faced_bet: u64,
    pub folded_to_bet: u64,
}

impl AddAssign for StyleCounts {
    fn add_assign(&mut self, other: Self) {
        self.hands += other.hands;
        self.voluntary += other.voluntary;
        self.preflop_raise += other.preflop_raise;
        self.saw_flop += other.saw_flop;
        self.showdown += other.showdown;
        self.postflop_actions += other.postflop_actions;
        self.postflop_aggressive += other.postflop_aggressive;
        self.faced_bet += other.faced_bet;
        self.folded_to_bet += other.folded_to_bet;
    }
}

/// Counts for every seat over `hands`, indexed by seat.
pub fn count(hands: &[HandLog], seats: usize) -> Vec<StyleCounts> {
    let mut counts = vec![StyleCounts::default(); seats];
    for hand in hands {
        add_hand(hand, &mut counts);
    }
    counts
}

fn add_hand(hand: &HandLog, counts: &mut [StyleCounts]) {
    let showdown = !hand.result.shown.is_empty();
    for start in &hand.seats {
        let seat = start.seat;
        let mine = || hand.actions.iter().filter(move |a| a.seat == seat);
        let c = &mut counts[seat];
        c.hands += 1;

        let preflop = || mine().filter(|a| a.street == Street::Preflop);
        if preflop().any(|a| matches!(a.action, Action::Call | Action::Raise { .. })) {
            c.voluntary += 1;
        }
        if preflop().any(|a| matches!(a.action, Action::Raise { .. })) {
            c.preflop_raise += 1;
        }

        let folded_preflop = preflop().any(|a| a.action == Action::Fold);
        if folded_preflop || hand.board.len() < 3 {
            continue;
        }
        c.saw_flop += 1;
        if showdown && !mine().any(|a| a.action == Action::Fold) {
            c.showdown += 1;
        }
    }

    // After the flop: a seat faces a bet once anyone has bet or raised on that street.
    let mut street = Street::Preflop;
    let mut bet_made = false;
    for action in hand.actions.iter().filter(|a| a.street != Street::Preflop) {
        if action.street != street {
            street = action.street;
            bet_made = false;
        }
        let c = &mut counts[action.seat];
        c.postflop_actions += 1;
        if bet_made {
            c.faced_bet += 1;
            if action.action == Action::Fold {
                c.folded_to_bet += 1;
            }
        }
        if let Action::Raise { .. } = action.action {
            c.postflop_aggressive += 1;
            bet_made = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TournamentConfig;
    use crate::tournament;

    #[test]
    fn counts_are_consistent() {
        let config: TournamentConfig = serde_json::from_str(
            r#"{ "seed": 3, "starting_stack": 10000, "hands_per_level": 1000,
                 "blind_levels": [{ "small": 50, "big": 100, "ante": 0 }],
                 "max_hands": 300, "rebuy": true, "equity_samples": 0,
                 "players": [{ "name": "A", "bot": "gto_lite" }, { "name": "B", "bot": "riverrat" },
                             { "name": "C", "bot": "foldbot" }] }"#,
        )
        .unwrap();
        let mut bots = config
            .players
            .iter()
            .enumerate()
            .map(|(seat, p)| crate::config::make_bot(&p.bot, config.bot_seed(seat)).unwrap())
            .collect::<Vec<_>>();
        let log = tournament::run(&config, &mut bots);
        let counts = count(&log.hands, 3);

        for c in &counts {
            assert_eq!(c.hands, 300);
            assert!(c.preflop_raise <= c.voluntary && c.voluntary <= c.hands);
            assert!(c.showdown <= c.saw_flop);
            assert!(c.postflop_aggressive <= c.postflop_actions);
            assert!(c.folded_to_bet <= c.faced_bet && c.faced_bet <= c.postflop_actions);
        }
        // The loose caller enters far more hands than the very tight folder.
        assert!(counts[1].voluntary > 3 * counts[2].voluntary);
    }
}
