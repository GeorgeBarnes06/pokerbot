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
cargo run --release -p trainer -- --iterations 10000000   # retrain CFR-7 (about 15 minutes)
cd viewer && npm install && npm run dev               # http://localhost:3000
```

## Layout

```text
crates/
  engine/   rules: cards, hand evaluator, betting, side pots, hand logs, equity analysis
  bots/     the Bot interface, the 8 models, MY-BOT, helpers, conformance tests
  runner/   plays a match from a config and writes its logs
  trainer/  trains CFR-7's strategy by self-play; writes crates/bots/data/cfr7.strategy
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
| Bots | All 8 play and have had several rounds of fixes; CFR-7 plays a strategy trained by self-play and is level with MY-BOT, the challenger. See [crates/bots/README.md](crates/bots/README.md) |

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
| `cfr7` | CFR-7 | Trained by self-play (CFR) for heads-up spots; equity and regret matching otherwise |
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
| CFR-7 | +54.2 | 4.6 | −17.5 | +98.4 | 1.6 |
| RIVERRAT | +10.3 | 5.0 | −34.0 | +114.4 | 3.8 |
| MONTE | +4.4 | 4.0 | −34.1 | +109.9 | 3.8 |
| TILT | −3.9 | 2.4 | −25.7 | +47.5 | 4.2 |
| BAYES | −8.5 | 2.4 | −29.6 | +58.4 | 4.8 |
| FOLDBOT | −9.5 | 1.1 | −20.2 | +12.7 | 4.4 |
| NASH | −19.2 | 1.8 | −44.8 | +21.0 | 6.1 |
| GTO-LITE | −27.8 | 1.6 | −49.0 | +3.2 | 7.2 |

CFR-7, playing its trained strategy whenever a hand is heads-up, now wins by a wide
margin, ahead in 46 of 50 runs; before training it was 7th (−18.1). It takes chips
from every bot, most from RIVERRAT (+19.9) and GTO-LITE (+14.6). RIVERRAT, which led
before, falls to second. GTO-LITE, whose bluffs RIVERRAT calls, loses the most.

MY-BOT against the field, `configs/my_bot.json` (MONTE sits out) and
`configs/my_bot_vs_monte.json` (MONTE in FOLDBOT's seat):

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| CFR-7 | +37.8 | 5.6 | −19.9 | +120.4 | 2.2 |
| MY-BOT | +36.4 | 5.5 | −13.2 | +126.6 | 2.0 |
| TILT | −3.8 | 3.0 | −21.9 | +97.7 | 4.4 |
| BAYES | −6.5 | 1.8 | −22.0 | +45.3 | 4.5 |
| FOLDBOT | −7.4 | 1.8 | −22.9 | +34.9 | 4.6 |
| RIVERRAT | −10.4 | 3.1 | −42.8 | +47.1 | 4.9 |
| NASH | −17.0 | 1.6 | −40.0 | +19.6 | 5.9 |
| GTO-LITE | −29.1 | 2.3 | −53.5 | +67.7 | 7.4 |

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +43.0 | 5.1 | −13.1 | +128.9 | 1.8 |
| CFR-7 | +42.4 | 6.0 | −16.7 | +141.7 | 2.2 |
| RIVERRAT | −3.2 | 4.3 | −41.2 | +91.3 | 4.6 |
| TILT | −5.9 | 2.2 | −24.2 | +51.1 | 4.3 |
| BAYES | −9.8 | 1.9 | −28.0 | +48.4 | 4.6 |
| MONTE | −18.0 | 2.1 | −44.4 | +22.1 | 5.6 |
| NASH | −19.6 | 2.0 | −41.0 | +22.1 | 5.8 |
| GTO-LITE | −28.9 | 2.5 | −49.3 | +31.9 | 7.1 |

CFR-7 and MY-BOT are level: the gap between them is far inside the error at both
tables, and MY-BOT finishes ahead of CFR-7 in 26 and 29 of the 50 runs. Head to head
CFR-7 takes +3.8 BB/100 from MY-BOT at one table and MY-BOT takes +1.8 at the other. MY-BOT still beats every other bot. Heads-up
(`configs/duel.json`), CFR-7 beats MONTE by +35.3 ± 1.6, ahead in all 50 runs (before
training, MONTE edged it by +4.5). Against `check_call` heads-up, every bot wins.

How the field got here: once MY-BOT was done the other models were made harder
(RIVERRAT's calls and value raises, big blind defence for NASH, GTO-LITE and BAYES),
which first cut MY-BOT's lead from about +70 to about +60 BB/100 and then, as RIVERRAT
fed it chips, raised it to about +75. Training CFR-7 then took MY-BOT to about +36 to +43.

### The trained strategy

`crates/trainer` trains CFR-7 by self-play on a simplified heads-up game (100 big
blinds deep, as the duel), defined in `crates/bots/src/cfr.rs`:

- **Moves:** fold, check or call, bet or raise half the pot, the pot, or all-in; at
  most four sized raises per street.
- **Hands:** the 169 starting hands before the flop; after it, ten groups by the share
  of the pot the hand wins against one random hand.
- **Memory:** a decision depends on the street, position, hand group, stack-to-pot
  ratio, whether this player raised last on the street before, and this street's
  moves. Forgetting earlier streets' moves lets any real hand that reaches heads-up,
  even from a full table, be looked up.
- **Training:** Monte Carlo CFR with external sampling, in parallel batches on every
  core, with later batches counting more (linear CFR). The average strategy is saved
  as `crates/bots/data/cfr7.strategy` (about 32,000 decisions, 400 KB), built into the
  bot.

At the table CFR-7 replays the street's real bets as the nearest simplified moves and
draws its move from the trained chances; with three or more players (and before the
flop at a full table) it plays its original equity-and-regret-matching way.

How long to train, 20 seeds each (BB/100 for CFR-7):

| Iterations | Training time (10 cores) | Duel vs MONTE | 8-bot table |
|---|---|---|---|
| None (original) | | −4.5 | −12.0 |
| 2 million | 3 minutes | +10.5 | +60.8 |
| 10 million (built in) | 15 minutes | +40.3 | +71.9 |
| 30 million | 50 minutes | +30.7 | +62.3 |

More training brings the strategy closer to one no opponent can beat, which is not
the same as the one that wins most from this field: 10 million did best.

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

The engine, runner, viewer, bots and trainer are complete; CFR-7 and MY-BOT are level
at the top. The bigger steps, roughly in order:

- **A better trained strategy.** CFR-7's training is done for heads-up spots. Next:
  more hand groups and bet sizes, groups judged against likely hands rather than
  random ones, and a strategy for the full table before the flop, where CFR-7 still
  plays its original way. Each needs retraining and measuring like the table above.
- **MY-BOT against CFR-7.** For the first time MY-BOT isn't clearly first. CFR-7's
  play is fixed, so MY-BOT could learn its habits like it learns the others'.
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
