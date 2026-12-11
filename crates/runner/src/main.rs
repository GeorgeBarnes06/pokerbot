//! Runs a match from a config file and writes its log to `logs/<config>-<seed>/`.
//!
//! Usage: `cargo run -p runner -- [config.json]` (defaults to `configs/default.json`).
//! Add `--seeds N` to play the config over N seeds and average the results instead
//! (see `benchmark`); that writes only `logs/benchmark-<config>.json`.
//!
//! The log folder holds `summary.json` (config, standings, one line per hand) and
//! `hands/<n>.json` with every hand in full, so the viewer never loads the whole match.

mod benchmark;
mod config;
mod head_to_head;
mod style;
mod tournament;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use config::{make_bot, TournamentConfig};
use serde::Serialize;
use tournament::TournamentLog;

fn main() -> ExitCode {
    let result = parse_args().and_then(|(path, seeds)| match seeds {
        Some(seeds) => load(&path).and_then(|config| benchmark::run(&config, &path, seeds)),
        None => run(&path),
    });

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The config path (default `configs/default.json`) and `--seeds N`, if given.
fn parse_args() -> Result<(PathBuf, Option<u64>), String> {
    let mut path = None;
    let mut seeds = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--seeds" {
            let n = args.next().ok_or("--seeds needs a number")?;
            let n: u64 = n.parse().map_err(|_| format!("--seeds: not a number: {n}"))?;
            if n == 0 {
                return Err("--seeds must be at least 1".into());
            }
            seeds = Some(n);
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected argument: {arg}"));
        }
    }
    let path = path.unwrap_or_else(|| PathBuf::from("configs/default.json"));
    Ok((path, seeds))
}

fn load(config_path: &Path) -> Result<TournamentConfig, String> {
    let text = fs::read_to_string(config_path)
        .map_err(|e| format!("reading {}: {e}", config_path.display()))?;
    TournamentConfig::from_json(&text)
}

fn run(config_path: &Path) -> Result<(), String> {
    let config = load(config_path)?;

    let mut bots = config
        .players
        .iter()
        .enumerate()
        .map(|(seat, p)| make_bot(&p.bot, config.bot_seed(seat)))
        .collect::<Result<Vec<_>, _>>()?;
    let log = tournament::run(&config, &mut bots);

    let stem = config_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("match");
    let out = PathBuf::from("logs").join(format!("{stem}-{}", config.seed));
    write_log(&out, &log)?;

    let status = if log.finished { "finished" } else { "stopped at max_hands" };
    let summary = log.summary();
    println!(
        "{} hands played ({status}) in {:.1}s, {:.0} hands/sec",
        log.hands.len(),
        log.elapsed_ms as f64 / 1000.0,
        summary.hands_per_second
    );
    for standing in &log.standings {
        let result = if config.is_cash() {
            format!(
                "{:+} chips ({:+.1} BB/100, {} rebuys)",
                standing.net_chips, standing.bb_per_100, standing.rebuys
            )
        } else {
            standing
                .busted_on_hand
                .map(|hand| format!("out on hand {hand}"))
                .unwrap_or_else(|| format!("{} chips", standing.final_stack))
        };
        println!("{:>2}. {} ({}) - {result}", standing.place, standing.name, standing.bot);
    }
    println!("log written to {}/", out.display());
    Ok(())
}

/// Replaces any earlier log for the same config and seed.
fn write_log(dir: &Path, log: &TournamentLog) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("clearing {}: {e}", dir.display()))?;
    }
    let hands_dir = dir.join("hands");
    fs::create_dir_all(&hands_dir).map_err(|e| format!("creating {}: {e}", hands_dir.display()))?;

    write_json(&dir.join("summary.json"), &log.summary())?;
    for hand in &log.hands {
        write_json(&hands_dir.join(format!("{}.json", hand.hand_number)), hand)?;
    }
    Ok(())
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let json = serde_json::to_string(value).map_err(|e| format!("encoding {}: {e}", path.display()))?;
    fs::write(path, json).map_err(|e| format!("writing {}: {e}", path.display()))
}
