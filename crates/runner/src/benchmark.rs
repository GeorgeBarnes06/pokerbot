//! Plays the same table over several seeds and averages each bot's result, because one
//! match is mostly luck: changing only the seed can reshuffle the whole order.
//!
//! Usage: `cargo run --release -p runner -- configs/default.json --seeds 5`
//!
//! Run `k` uses seed `config.seed + k` and rotates the seating by `k` places, so no bot
//! keeps the same neighbours every run. Matches run in parallel and write no hand logs;
//! the averages go to `logs/benchmark-<config>.json` for the viewer.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;

use serde::Serialize;

use crate::config::{make_bot, TournamentConfig};
use crate::head_to_head;
use crate::style::{self, StyleCounts};
use crate::tournament;

/// One bot's results across every run.
struct BotResults {
    name: String,
    bot: String,
    bb_per_100: Vec<f64>,
    places: Vec<usize>,
    style: StyleCounts,
    /// Chips taken from each other bot, by name, over every run.
    won_from: BTreeMap<String, u64>,
}

impl BotResults {
    fn mean(&self) -> f64 {
        self.bb_per_100.iter().sum::<f64>() / self.bb_per_100.len() as f64
    }

    /// Standard error of the mean: how far the average could be off from luck alone.
    /// About two of these either side of the mean covers the true value 95% of the time.
    fn standard_error(&self) -> f64 {
        let n = self.bb_per_100.len() as f64;
        if n < 2.0 {
            return f64::NAN;
        }
        let mean = self.mean();
        let variance = self
            .bb_per_100
            .iter()
            .map(|x| (x - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        (variance / n).sqrt()
    }

    fn average_place(&self) -> f64 {
        self.places.iter().sum::<usize>() as f64 / self.places.len() as f64
    }
}

pub fn run(config: &TournamentConfig, config_path: &Path, seeds: u64) -> Result<(), String> {
    if !config.is_cash() {
        return Err("the benchmark needs a cash config (rebuy or reset_stacks_each_hand)".into());
    }
    println!(
        "benchmark: {seeds} runs of {} hands, seeds {}..={}",
        config.max_hands,
        config.seed,
        config.seed + seeds - 1
    );

    // Every run in its own thread: matches don't share anything.
    let standings = thread::scope(|scope| {
        let handles: Vec<_> = (0..seeds)
            .map(|k| scope.spawn(move || play_one(config, k)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a benchmark run panicked"))
            .collect::<Result<Vec<_>, _>>()
    })?;

    // Collect each bot's results by name (seats move between runs).
    let mut by_name: BTreeMap<String, BotResults> = BTreeMap::new();
    for (run, styles, won_from) in &standings {
        for standing in run {
            let entry = by_name
                .entry(standing.name.clone())
                .or_insert_with(|| BotResults {
                    name: standing.name.clone(),
                    bot: standing.bot.clone(),
                    bb_per_100: Vec::new(),
                    places: Vec::new(),
                    style: StyleCounts::default(),
                    won_from: BTreeMap::new(),
                });
            entry.bb_per_100.push(standing.bb_per_100);
            entry.places.push(standing.place);
            entry.style += styles[standing.seat];
            for other in run.iter().filter(|o| o.seat != standing.seat) {
                *entry.won_from.entry(other.name.clone()).or_default() +=
                    won_from[standing.seat][other.seat];
            }
        }
    }

    let mut results: Vec<BotResults> = by_name.into_values().collect();
    results.sort_by(|a, b| b.mean().total_cmp(&a.mean()));
    print_table(&results);

    let stem = config_path.file_stem().and_then(|s| s.to_str()).unwrap_or("match");
    let out = Path::new("logs").join(format!("benchmark-{stem}.json"));
    write_report(&out, config, seeds, &results)?;
    println!("results written to {}", out.display());
    Ok(())
}

/// What `logs/benchmark-<config>.json` holds (mirrored in viewer/types/log.ts).
#[derive(Serialize)]
struct Report<'a> {
    config: &'a TournamentConfig,
    seeds: u64,
    first_seed: u64,
    hands_per_run: u64,
    bots: Vec<BotReport>,
}

#[derive(Serialize)]
struct BotReport {
    name: String,
    bot: String,
    mean_bb_per_100: f64,
    /// Standard error of the mean; null with a single run.
    standard_error: Option<f64>,
    worst: f64,
    best: f64,
    average_place: f64,
    /// BB/100 in each run, in seed order.
    runs: Vec<f64>,
    /// How it played, summed over every run.
    style: StyleCounts,
    /// Chips it took from each other bot, by name, summed over every run.
    won_from: BTreeMap<String, u64>,
}

fn write_report(
    path: &Path,
    config: &TournamentConfig,
    seeds: u64,
    results: &[BotResults],
) -> Result<(), String> {
    let bots = results
        .iter()
        .map(|r| BotReport {
            name: r.name.clone(),
            bot: r.bot.clone(),
            mean_bb_per_100: r.mean(),
            standard_error: Some(r.standard_error()).filter(|e| e.is_finite()),
            worst: r.bb_per_100.iter().copied().fold(f64::INFINITY, f64::min),
            best: r.bb_per_100.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            average_place: r.average_place(),
            runs: r.bb_per_100.clone(),
            style: r.style,
            won_from: r.won_from.clone(),
        })
        .collect();
    let report = Report {
        config,
        seeds,
        first_seed: config.seed,
        hands_per_run: config.max_hands,
        bots,
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(&report).map_err(|e| format!("encoding report: {e}"))?;
    fs::write(path, json).map_err(|e| format!("writing {}: {e}", path.display()))
}

/// One run's standings, how each seat played, and `won_from[winner][loser]` by seat.
type RunResult = (Vec<tournament::Standing>, Vec<StyleCounts>, Vec<Vec<u64>>);

/// Plays run `k`: seed `config.seed + k`, seating rotated by `k`, no equity figures.
/// Returns the standings and how each seat played.
fn play_one(
    config: &TournamentConfig,
    k: u64,
) -> Result<RunResult, String> {
    let mut config = config.clone();
    config.seed += k;
    config.equity_samples = 0;
    let shift = k as usize % config.players.len();
    config.players.rotate_left(shift);

    let mut bots = config
        .players
        .iter()
        .enumerate()
        .map(|(seat, p)| make_bot(&p.bot, config.bot_seed(seat)))
        .collect::<Result<Vec<_>, _>>()?;
    let log = tournament::run(&config, &mut bots);
    println!("  seed {} done", config.seed);
    let styles = style::count(&log.hands, config.players.len());
    let won_from = head_to_head::count(&log.hands, config.players.len());
    Ok((log.standings, styles, won_from))
}

fn print_table(results: &[BotResults]) {
    println!();
    println!(
        "{:<10} {:>10} {:>8} {:>9} {:>9} {:>7}",
        "bot", "BB/100", "± error", "worst", "best", "place"
    );
    for bot in results {
        let worst = bot.bb_per_100.iter().copied().fold(f64::INFINITY, f64::min);
        let best = bot
            .bb_per_100
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        println!(
            "{:<10} {:>+10.1} {:>8.1} {:>+9.1} {:>+9.1} {:>7.1}",
            bot.name,
            bot.mean(),
            bot.standard_error(),
            worst,
            best,
            bot.average_place()
        );
    }
    println!();
    println!("± error: standard error of the mean. Two bots whose averages are closer than");
    println!("about twice their errors can't be told apart yet: add more seeds.");
}

#[cfg(test)]
mod tests {
    use super::BotResults;

    fn results(values: &[f64]) -> BotResults {
        BotResults {
            name: "X".into(),
            bot: "x".into(),
            bb_per_100: values.to_vec(),
            places: vec![1; values.len()],
            style: Default::default(),
            won_from: Default::default(),
        }
    }

    #[test]
    fn mean_and_error() {
        let bot = results(&[10.0, 20.0, 30.0, 40.0]);
        assert_eq!(bot.mean(), 25.0);
        // Sample standard deviation 12.91, over sqrt(4).
        assert!((bot.standard_error() - 6.455).abs() < 0.01);
    }

    #[test]
    fn one_run_has_no_error() {
        assert!(results(&[5.0]).standard_error().is_nan());
    }
}
