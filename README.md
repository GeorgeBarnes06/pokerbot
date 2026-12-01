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

Two 10,000-hand matches at the 8-bot table (`configs/default.json`), differing only
in the seed:

| Bot | Seed 1: BB/100 | Seed 2: BB/100 |
|---|---|---|
| GTO-LITE | **+53.3** (1st) | +2.9 (4th) |
| CFR-7 | +31.8 (2nd) | −44.7 (8th) |
| TILT | +4.6 (3rd) | −5.4 (5th) |
| FOLDBOT | −1.3 (4th) | **+56.4** (1st) |
| NASH | −4.8 (5th) | +32.0 (2nd) |
| BAYES | −6.2 (6th) | −7.3 (6th) |
| RIVERRAT | −36.4 (7th) | +8.2 (3rd) |
| MONTE | −41.0 (8th) | −42.0 (7th) |

The order swings a lot between seeds, so a single match says little; only MONTE's
loss is consistent. Against `check_call` heads-up, every bot wins.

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
