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
| MY-BOT | +56.5 | 5.5 | −10.3 | +126.4 | 1.5 |
| CFR-7 | +24.0 | 6.5 | −38.4 | +108.0 | 3.4 |
| TILT | −5.3 | 2.6 | −22.8 | +70.6 | 4.4 |
| BAYES | −7.6 | 1.4 | −22.1 | +30.6 | 4.2 |
| FOLDBOT | −9.0 | 1.2 | −23.5 | +17.9 | 4.3 |
| RIVERRAT | −13.2 | 2.9 | −46.0 | +51.9 | 5.3 |
| NASH | −17.2 | 1.7 | −38.0 | +27.6 | 5.8 |
| GTO-LITE | −28.2 | 1.7 | −50.9 | +11.4 | 7.2 |

| Bot | Average BB/100 | ± error | Worst run | Best run | Average place |
|---|---|---|---|---|---|
| MY-BOT | +59.9 | 4.8 | −13.3 | +126.7 | 1.5 |
| CFR-7 | +30.2 | 5.6 | −28.5 | +118.9 | 2.5 |
| RIVERRAT | −1.1 | 3.9 | −40.0 | +78.2 | 4.3 |
| TILT | −5.5 | 2.3 | −26.2 | +59.4 | 4.2 |
| BAYES | −10.6 | 1.7 | −28.0 | +25.0 | 4.6 |
| MONTE | −18.9 | 2.8 | −46.1 | +67.4 | 5.7 |
| NASH | −22.2 | 1.6 | −37.9 | +6.2 | 5.9 |
| GTO-LITE | −31.8 | 1.4 | −52.1 | −10.4 | 7.3 |

MY-BOT is first at both tables again, ahead of CFR-7 by 32.5 and 29.7 BB/100, and
takes +11.5 and +13.1 BB/100 from it head to head. It finishes ahead of CFR-7 in 35 and 34
of the 50 runs, so CFR-7 still wins plenty of single runs (the tables run deep:
with rebuys, winners' stacks reach thousands of big blinds, so a few pots swing a run).
Four changes against CFR-7 did it. First, a read: CFR-7 re-raises about 23% of single raises before the flop (every other bot about
3%) but folds about 80% of the time when raised again, so MY-BOT now raises again with
every hand it opens from late position. Before that read the two were level (+36.4 and
+43.0 against CFR-7's +37.8 and +42.4); on 50 other seeds the read was worth +2.8 and
+4.1 BB/100 to MY-BOT and cost CFR-7 5.0 and 4.5. Playing the trained strategy
heads-up made MY-BOT worse (+27.1 and +38.1, with or without adjusting it to its reads), so
it keeps its own play. Second, MY-BOT had called CFR-7 a maniac (it raises 26% of hands
before the flop) and so read its raises of a bet after the flop as light; they come from
its best hands, and calling them cost MY-BOT about 140 BB a time. Giving any raise of a
bet a strong range was worth +4.8 and +8.0 BB/100 at MY-BOT's own table (two sets of 50
seeds) and nothing either way at the MONTE table. Third, a range that depends on the
board: heads-up, when its bet is raised, MY-BOT now plays against the best 30% of hands
on that board, not a list of starting hands (it had called river raises with a flush
against full houses). Over two sets of 50 seeds that was worth +4.1 BB/100 on average
(the best 15% instead: +2.5). Fourth, the same on the river for bets as well as raises:
the best 40% of hands on the board for a bet, 15% for a raise (CFR-7's river bets come
from its strong groups, but MY-BOT, calling it a maniac, had given them a loose range).
That was worth +6.3 BB/100 on average and gained at all four tables. MY-BOT still beats every other bot. Heads-up
(`configs/duel.json`), CFR-7 beats MONTE by +35.3 ± 1.6, ahead in all 50 runs (before
training, MONTE edged it by +4.5). Against `check_call` heads-up, every bot wins.

How the field got here: once MY-BOT was done the other models were made harder
(RIVERRAT's calls and value raises, big blind defence for NASH, GTO-LITE and BAYES),
which first cut MY-BOT's lead from about +70 to about +60 BB/100 and then, as RIVERRAT
fed it chips, raised it to about +75. Training CFR-7 then took MY-BOT to about +36 to +43, and the re-raise read back up to
about +57 to +60, after the re-raise read, the strong range for raised bets and the
board-based ranges.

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

The engine, runner, viewer, bots and trainer are complete; MY-BOT is first, CFR-7
second. The bigger steps, roughly in order:

- **A better trained strategy.** CFR-7's training is done for heads-up spots. Next:
  more hand groups and bet sizes, groups judged against likely hands rather than
  random ones, and a strategy for the full table before the flop, where CFR-7 still
  plays its original way. Each needs retraining and measuring like the table above.
- **MY-BOT against CFR-7.** The re-raise read is the first of CFR-7's habits MY-BOT
  uses. Calling its re-raises wider instead was about even. Its postflop play (equity
  and trained strategy) hasn't been studied yet.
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
