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
| Bots | All 8 play and have had two rounds of fixes; MY-BOT, the challenger, wins every table it plays. See [crates/bots/README.md](crates/bots/README.md) |

## The bots

| Config name | Bot | How it plays |
|---|---|---|
| `foldbot` | FOLDBOT | Very tight: plays about 6% of hands, bets strong hands, folds the rest |
| `riverrat` | RIVERRAT | Loose: calls with about 20% of hands, chases draws to the river, raises only strong hands |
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
| RIVERRAT | +39.9 | 7.0 | −45.0 | +129.4 | 2.9 |
| MONTE | +25.8 | 5.1 | −28.4 | +123.6 | 2.6 |
| TILT | +0.6 | 3.2 | −28.3 | +81.4 | 4.1 |
| FOLDBOT | −4.6 | 1.7 | −20.9 | +23.4 | 4.2 |
| BAYES | −6.9 | 2.8 | −29.0 | +52.1 | 4.9 |
| NASH | −14.1 | 2.1 | −44.8 | +37.8 | 5.3 |
| CFR-7 | −18.1 | 5.1 | −78.5 | +79.8 | 5.6 |
| GTO-LITE | −22.6 | 3.3 | −46.1 | +77.1 | 6.4 |

RIVERRAT now comes first: still a calling station, but one that no longer pays any
price to see a card and raises its strong hands, which the tight bots pay off. MONTE,
playing nearly half its hands against a field that folds too often, is second. CFR-7
swings the most; GTO-LITE, whose bluffs RIVERRAT calls, loses the most.

MY-BOT against the field, `configs/my_bot.json` (MONTE sits out) and
`configs/my_bot_vs_monte.json` (MONTE in FOLDBOT's seat):

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +73.6 | 5.6 | −14.4 | +145.7 | 1.5 |
| RIVERRAT | +7.5 | 4.2 | −42.3 | +87.4 | 3.8 |
| TILT | +0.2 | 3.9 | −22.5 | +114.1 | 4.3 |
| BAYES | −3.5 | 2.4 | −28.3 | +54.3 | 4.2 |
| FOLDBOT | −4.6 | 2.5 | −23.6 | +71.9 | 4.3 |
| NASH | −6.4 | 2.3 | −35.1 | +33.1 | 4.5 |
| GTO-LITE | −24.4 | 2.8 | −50.2 | +42.7 | 6.3 |
| CFR-7 | −42.4 | 4.0 | −82.8 | +67.1 | 7.2 |

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +79.3 | 3.5 | +31.8 | +134.8 | 1.2 |
| RIVERRAT | +12.1 | 4.7 | −43.8 | +111.2 | 3.4 |
| TILT | +1.5 | 3.4 | −26.8 | +85.3 | 4.0 |
| MONTE | −4.8 | 3.1 | −46.2 | +45.6 | 4.4 |
| BAYES | −9.9 | 2.0 | −31.4 | +26.8 | 4.8 |
| NASH | −14.8 | 1.9 | −45.1 | +16.5 | 4.9 |
| GTO-LITE | −25.3 | 3.0 | −54.8 | +61.2 | 6.3 |
| CFR-7 | −38.1 | 3.0 | −74.0 | +24.3 | 7.0 |

MY-BOT finishes first in both, ahead in 97 of the 100 runs, and beats every bot head to
head. Its smallest edges are against the other tight bots (NASH +2.3 to +3.9 BB/100,
FOLDBOT +5.2); its biggest against CFR-7 (+19 to +22) and RIVERRAT (+17 to +20), whose
raises it reads as a caller's. Heads-up
(`configs/duel.json`), MONTE edges CFR-7 by +4.5 ± 2.6. Against `check_call` heads-up,
every bot wins.

The field was made harder once MY-BOT was done (see "Where next" for what was changed):
MY-BOT's lead fell from about +70 to about +60 BB/100. Teaching RIVERRAT to raise its
strong hands then took it to first at the main table, but gave MY-BOT more chips
(about +60 to about +75): the tight bots pay RIVERRAT, and MY-BOT doesn't.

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
- **An even harder field.** Two rounds of fixes are done: RIVERRAT stopped overpaying
  (-24 to +16 BB/100) and raises its strong hands (to +40), NASH, GTO-LITE and BAYES
  defend their big blinds, and CFR-7 avoids raising wars. A stronger bot isn't
  always a harder field: RIVERRAT's raises made MY-BOT win more. The remaining gaps
  are listed in [crates/bots/README.md](crates/bots/README.md).
- **MY-BOT's remaining leaks:** the small blind (about -4 BB/100 folding to raises;
  re-raising steals from it gained nothing) and folding after the flop to bets that
  turn out to be bluffs.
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
