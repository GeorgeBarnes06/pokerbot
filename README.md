# Pokerbot

A No-Limit Texas Hold'em engine in Rust for matches between 8 bots, with a
Next.js viewer that replays every hand.

The format follows the [No Limit bot tournament](https://pokerbot.sequoiacap.com/):
8 bots per table, blinds 50/100, 10,000-chip stacks with rebuys, 10,000 hands,
ranked by net chips and big blinds per 100 hands.

## Quick start

```bash
cargo run --release -p runner                         # 8-bot match -> logs/default-1/
cargo run --release -p runner -- configs/duel.json    # heads-up duel -> logs/duel-1/
cargo run --release -p runner -- configs/default.json --seeds 5   # average over 5 seeds, no logs
cd viewer && npm install && npm run dev               # http://localhost:3000
```

## Layout

```text
crates/
  engine/   rules: cards, hand evaluator, betting, side pots, hand logs, equity analysis
  bots/     the Bot interface, 8 model stubs, helpers, conformance tests
  runner/   plays a match from a config and writes its logs
configs/    match configs (default.json: 8-bot table, duel.json: heads-up)
logs/       match output, one folder per match (git-ignored)
viewer/     Next.js app: live tables, leaderboard, hand replays
```

## Status

| Part | State |
|---|---|
| Engine | Complete: dealing, blinds/antes, betting with min-raise and all-in rules, side and split pots, showdown |
| Runner | Cash format with rebuys, heads-up duel (stacks reset every hand), elimination tournament |
| Viewer | Live tables (hand grid, 8-seat table, action strips), leaderboard, paged hand list, replays |
| Bots | Basic versions of all 8 play; improving them is next. See [crates/bots/README.md](crates/bots/README.md) |

## The bots

| Config name | Bot | How it plays |
|---|---|---|
| `foldbot` | FOLDBOT | Very tight: plays about 6% of hands, bets strong hands, folds the rest |
| `riverrat` | RIVERRAT | Loose and passive: calls with about 20% of hands and chases draws to the river |
| `tilt` | TILT | FOLDBOT's style, loosened by a mood that rises with losses and cools each hand |
| `monte` | MONTE | Monte Carlo equity against random hands; bets, calls or folds by expected chips |
| `gto_lite` | GTO-LITE | Range charts, two bet sizes, and random mixing in close spots |
| `bayes` | BAYES | Counts each opponent's habits; calls loose raisers, bluffs players who fold a lot |
| `nash` | NASH | Push/fold when short; otherwise charts and balanced bluffing at one bet size |
| `cfr7` | CFR-7 | Equity against likely ranges, then a mixed choice by regret matching |
| `check_call` | Baseline | Always checks or calls |

### Results

One match is mostly luck, so compare bots with the benchmark: `--seeds N` plays the
config N times (seed `seed + k`, seating rotated by `k`), in parallel, and prints each
bot's average BB/100 with its standard error. Five seeds take about 80 seconds.

`configs/default.json --seeds 5` (10,000 hands each):

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| CFR-7 | +61.8 | 29.8 | −1.5 | +149.5 | 2.0 |
| GTO-LITE | +27.2 | 17.4 | −15.9 | +79.4 | 2.8 |
| BAYES | +26.7 | 24.4 | −7.1 | +119.9 | 3.6 |
| FOLDBOT | +0.9 | 4.4 | −6.2 | +18.3 | 3.8 |
| NASH | −3.1 | 8.7 | −15.9 | +30.5 | 4.8 |
| TILT | −6.6 | 6.4 | −25.0 | +10.4 | 4.6 |
| RIVERRAT | −29.0 | 5.7 | −42.9 | −10.9 | 6.4 |
| MONTE | −77.9 | 12.2 | −113.7 | −41.0 | 8.0 |

Only the ends are clear so far: MONTE and RIVERRAT lose in every run. The top three
are within each other's errors, so more seeds are needed to separate them. Against
`check_call` heads-up, every bot wins.

The design guide, rules every bot must follow (legal moves, seeded randomness,
100 ms per decision) and the figure-to-data map are in
[crates/bots/README.md](crates/bots/README.md).

## Configs

| Field | Meaning |
|---|---|
| `seed` | Seeds every shuffle and each bot; the same config replays the same match |
| `starting_stack`, `blind_levels`, `hands_per_level` | Stakes; one level means fixed blinds |
| `max_hands` | Match length (or a safety stop for elimination) |
| `rebuy` | Top a stack back up when it falls below one big blind |
| `reset_stacks_each_hand` | Duel format: every stack resets before each hand |
| `equity_samples` | Run-outs per street for the equity figures (0 = off; about 20 s per 10,000 8-bot hands at 100) |
| `players` | One `{ "name", "bot" }` per seat |

## Checks

```bash
cargo test --workspace          # engine, runner, and bot conformance
cargo test --release -p bots    # adds the 100 ms decision budget
cargo clippy --workspace --all-targets
cd viewer && npx tsc --noEmit && npm run lint
```
