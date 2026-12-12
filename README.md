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
  bots/     the Bot interface, the 8 models, MY-BOT, helpers, conformance tests
  runner/   plays a match from a config and writes its logs
configs/    match configs (default.json: 8-bot table, duel.json: heads-up, my_bot.json and
            my_bot_vs_monte.json: MY-BOT's table, with FOLDBOT or MONTE in the eighth seat)
logs/       match output, one folder per match (git-ignored)
viewer/     Next.js app: benchmarks, style map, head-to-head grid, live tables, replays
```

## Status

| Part | State |
|---|---|
| Engine | Complete: dealing, blinds/antes, betting with min-raise and all-in rules, side and split pots, showdown |
| Runner | Cash format with rebuys, heads-up duel (stacks reset every hand), elimination tournament |
| Viewer | Benchmark chart, style map, who-beats-whom grid, live tables, leaderboard, paged hand list, replays |
| Bots | All 8 play and have been improved once; MY-BOT, the challenger, wins every table it plays. See [crates/bots/README.md](crates/bots/README.md) |

## The bots

| Config name | Bot | How it plays |
|---|---|---|
| `foldbot` | FOLDBOT | Very tight: plays about 6% of hands, bets strong hands, folds the rest |
| `riverrat` | RIVERRAT | Loose and passive: calls with about 20% of hands and chases draws to the river |
| `tilt` | TILT | FOLDBOT's style, loosened by a mood that rises with losses and cools each hand |
| `monte` | MONTE | Monte Carlo equity against likely hands; bets, calls or folds by expected chips |
| `gto_lite` | GTO-LITE | Range charts, two bet sizes, and random mixing in close spots |
| `bayes` | BAYES | Counts each opponent's habits; calls loose raisers, bluffs players who fold a lot |
| `nash` | NASH | Push/fold when short; otherwise charts and balanced bluffing at one bet size |
| `cfr7` | CFR-7 | Equity against likely ranges, then a mixed choice by regret matching |
| `my_bot` | MY-BOT | The challenger: tight-aggressive by position, reads on each opponent, range equity after the flop |
| `check_call` | Baseline | Always checks or calls |

### Results

One match is mostly luck, so compare bots with the benchmark: `--seeds N` plays the
config N times (seed `seed + k`, seating rotated by `k`), in parallel, and prints each
bot's average BB/100 with its standard error. Five seeds take about 80 seconds.

Final results, 50 seeds of 10,000 hands each (500,000 hands per table).

The eight models, `configs/default.json`:

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MONTE | +49.7 | 3.4 | +3.5 | +101.1 | 1.4 |
| BAYES | +3.2 | 3.8 | −19.3 | +105.1 | 4.2 |
| TILT | +0.8 | 2.5 | −25.1 | +63.2 | 4.0 |
| FOLDBOT | −2.3 | 1.9 | −22.6 | +38.6 | 4.0 |
| GTO-LITE | −3.6 | 3.3 | −41.5 | +70.0 | 4.5 |
| NASH | −9.7 | 1.9 | −33.0 | +20.8 | 5.2 |
| CFR-7 | −12.9 | 5.2 | −65.0 | +103.8 | 5.7 |
| RIVERRAT | −25.2 | 1.6 | −48.1 | +3.2 | 7.0 |

MONTE wins clearly by playing nearly half its hands against a field that folds too
often. RIVERRAT, which calls too much, loses in almost every run. CFR-7 swings the most.

MY-BOT against the field, `configs/my_bot.json` (MONTE sits out) and
`configs/my_bot_vs_monte.json` (MONTE in FOLDBOT's seat):

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +69.4 | 4.1 | +0.2 | +128.4 | 1.3 |
| BAYES | +4.5 | 3.2 | −17.2 | +87.8 | 3.8 |
| TILT | +2.4 | 3.6 | −17.6 | +102.1 | 4.0 |
| FOLDBOT | −0.6 | 2.5 | −22.0 | +76.9 | 4.0 |
| NASH | −1.7 | 2.0 | −28.0 | +30.9 | 4.0 |
| GTO-LITE | −7.4 | 2.2 | −30.9 | +42.1 | 4.9 |
| RIVERRAT | −28.2 | 1.5 | −50.5 | −7.1 | 6.9 |
| CFR-7 | −38.4 | 3.6 | −65.6 | +43.0 | 7.2 |

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +75.3 | 5.1 | +1.2 | +170.7 | 1.4 |
| MONTE | +16.2 | 3.6 | −23.2 | +65.8 | 3.1 |
| TILT | +6.3 | 3.5 | −21.4 | +94.9 | 3.8 |
| BAYES | −6.4 | 2.0 | −29.8 | +34.0 | 4.5 |
| NASH | −7.3 | 2.0 | −36.4 | +26.6 | 4.5 |
| GTO-LITE | −8.5 | 2.4 | −41.8 | +36.3 | 4.9 |
| CFR-7 | −34.6 | 4.0 | −83.0 | +44.2 | 6.6 |
| RIVERRAT | −41.0 | 2.0 | −64.0 | −3.5 | 7.3 |

MY-BOT finishes ahead in all 100 runs and beats every bot head to head. Its smallest
edges are against the other tight bots (NASH +1.0 BB/100, FOLDBOT +4.4); its biggest
against CFR-7 (+20) and MONTE (+16.5). Heads-up (`configs/duel.json`), MONTE edges
CFR-7 by +4.5 ± 2.6. Against `check_call` heads-up, every bot wins.

What made MY-BOT win, each step measured over 10 to 20 seeds:

| Step | Gain |
|---|---|
| First full version: tight-aggressive ranges by position, range equity after the flop, opponent reads with priors, tuned call margin | +66 BB/100 at its table (MONTE then the weakest bot) |
| Spotting maniacs (raise more than 25% of hands) and playing back | +11 against MONTE |
| Defending the big blind against small raises (it folded 84% of them) | +7 to +10 |
| Calling JJ, TT and AQ against loose re-raisers instead of folding | +1 to +13 |

Each benchmark also records who took chips from whom (in every hand, a loser's chips
are shared among that hand's winners in proportion to what each won). The viewer's
home page shows it as a grid per benchmark, and each match page has one for its match.

## Where next

The engine, runner, viewer and bots are complete, and MY-BOT wins clearly; further
tweaks to it now gain a few BB/100 each. The bigger steps, roughly in order:

- **A trained strategy.** The real version of CFR-7: a separate program that plays
  millions of hands against itself on a simplified game and writes a strategy file
  the bot loads. Weeks of work, and the most likely way to beat MY-BOT.
- **MY-BOT against stronger fields.** Each model's known gaps are listed in
  [crates/bots/README.md](crates/bots/README.md); fixing them makes a harder test.
- **MY-BOT's remaining leaks:** the small blind (about -4 BB/100 folding to raises)
  and folding after the flop to bets that turn out to be bluffs.
- **Viewer:** a page per bot, benchmark history over time, filters for the hand list.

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
