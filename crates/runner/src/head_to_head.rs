//! Who takes chips from whom. In every hand, each loser's chips are shared among that
//! hand's winners in proportion to what each won, so a three-way pot counts against
//! both losers. Summed over a match, `won_from[a][b]` is the chips seat `a` took from
//! seat `b`; `a`'s net against `b` is `won_from[a][b] - won_from[b][a]`.

use engine::log::HandLog;

/// `won_from[winner][loser]` in chips over `hands`, for `seats` seats.
pub fn count(hands: &[HandLog], seats: usize) -> Vec<Vec<u64>> {
    let mut won_from = vec![vec![0.0_f64; seats]; seats];
    for hand in hands {
        let net: Vec<(usize, i64)> = hand
            .seats
            .iter()
            .map(|s| (s.seat, hand.final_stacks[s.seat] as i64 - s.stack as i64))
            .collect();
        let total_won: i64 = net.iter().map(|&(_, n)| n.max(0)).sum();
        if total_won == 0 {
            continue;
        }
        for &(winner, won) in net.iter().filter(|&&(_, n)| n > 0) {
            let share = won as f64 / total_won as f64;
            for &(loser, lost) in net.iter().filter(|&&(_, n)| n < 0) {
                won_from[winner][loser] += share * (-lost) as f64;
            }
        }
    }
    won_from
        .into_iter()
        .map(|row| row.into_iter().map(|c| c.round() as u64).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::TournamentConfig;
    use crate::tournament;

    #[test]
    fn pairs_add_up_to_each_seats_result() {
        let config: TournamentConfig = serde_json::from_str(
            r#"{ "seed": 5, "starting_stack": 10000, "hands_per_level": 1000,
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
        let won_from = count(&log.hands, 3);

        for (seat, row) in won_from.iter().enumerate() {
            assert_eq!(row[seat], 0, "nobody wins from themselves");
            // Net against everyone = the seat's own result over the match (rounding aside).
            let net: i64 = (0..3)
                .map(|other| row[other] as i64 - won_from[other][seat] as i64)
                .sum();
            let actual: i64 = log
                .hands
                .iter()
                .filter_map(|h| h.seats.iter().find(|s| s.seat == seat).map(|s| (h, s)))
                .map(|(h, s)| h.final_stacks[seat] as i64 - s.stack as i64)
                .sum();
            assert!((net - actual).abs() <= 3, "seat {seat}: {net} vs {actual}");
        }
    }
}
