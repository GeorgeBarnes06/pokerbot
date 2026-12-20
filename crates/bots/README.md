# Bots

Eight models, one file each, all playing the format from the reference site:
8-handed No-Limit Hold'em, blinds 50/100, 10,000-chip stacks, rebuys, 10,000 hands.

| File | Name | How it plays |
|---|---|---|
| `src/foldbot.rs` | FOLDBOT | Very tight: plays about 6% of hands, bets strong hands, folds the rest |
| `src/riverrat.rs` | RIVERRAT | Loose: calls with about 20% of hands, chases draws, raises only strong hands |
| `src/tilt.rs` | TILT | FOLDBOT's style, loosened by a mood that `observe` updates after losses |
| `src/monte.rs` | MONTE | Monte Carlo equity against likely hands, compared in expected chips |
| `src/gto_lite.rs` | GTO-LITE | Range charts, two bet sizes, `rng` mixing in close spots |
| `src/bayes.rs` | BAYES | Per-opponent stats from `observe`; exploits loose raisers and folders |
| `src/nash.rs` | NASH | Push/fold when short, balanced bluffing at one bet size otherwise |
| `src/cfr7.rs` | CFR-7 | Trained heads-up strategy (`src/cfr.rs`, `crates/trainer`); range equity and regret matching otherwise |
| `src/my_bot.rs` | MY-BOT | The challenger: position ranges, opponent reads, range equity postflop |

Every model has a working version, and MY-BOT is the challenger built to beat them.
Each file's **Design** block describes it, its parameters and its test results.

## Designing a model

1. Fill in the **Design** block at the top of the model's file: idea, inputs,
   memory, parameters, expected result.
2. Replace the placeholder body of `decide`. Return an `Action`; push short
   lines to `notes` to explain the choice (they show in replays, never to
   other bots).
3. If the model learns or remembers, implement `observe`. It is called after
   every hand with the log as this seat may see it.
4. Run the checks and a match (below).

### What a bot can see: `PlayerView`

| Field | Meaning |
|---|---|
| `hole_cards` | Your two cards |
| `board` | Community cards so far |
| `street` | `Preflop`, `Flop`, `Turn`, `River` |
| `pot`, `current_bet`, `to_call` | Chips in the middle, the bet to match, what you owe |
| `legal` | `can_check`, `call_amount`, `raise_range: Option<(min, max)>` |
| `seats` | Every seat's name, stack, status, bets (no hole cards) |
| `button`, `blinds`, `hand_number` | Table position and stakes |
| `history` | Every action this hand, with think times (other bots' notes removed) |

### Helpers: `bots::kit`

They read the table and build legal actions; they don't decide anything.

- `check_or_call`, `check_or_fold`, `all_in`
- `raise_to(view, to)`, `raise_pot_fraction(view, 0.66)`: clamped into the legal range
- `pot_odds`, `stack_in_big_blinds`, `players_in_hand`, `seats_after_button`
- `actions_this_street`, `raises_this_street`
- `preflop_key(cards)`: `"AKs"`, `"T9o"`, `"QQ"`
- `made_hand(view)`: your best five-card hand on the flop, turn or river (`None` preflop)
- `equity_vs_random(view, opponents, samples, rng)`: your share of the pot against random
  hands, from what you can see (about 13 ms for 7 opponents at 1,000 samples)
- `equity_vs_range(view, opponents, range, samples, rng)`: the same, with each opponent's
  hand drawn from a list such as `&["AA", "AKs"]` (for opponents whose betting says they
  rarely hold junk)
- `has_flush_draw(view)`, `has_straight_draw(view)`: four to a flush, or an open-ended
  straight draw, using at least one of your hole cards
- `describe(action)`: `"raise to 300"`, for notes
- `engine::evaluator::evaluate_best(&cards)` ranks any 5 to 7 cards

`engine::analysis` computes equity with **every** hand known. It is for figures
only: a bot calling it would be cheating, and it never sees other players' cards anyway.

### Rules every model must follow

- **Legal moves only.** An illegal action is replaced by check/fold and counts
  against you. Use `view.legal` or the `kit` raise helpers.
- **Repeatable.** Use the bot's own `rng` (seeded per seat) for every random
  choice, never `rand::thread_rng()`, so a seed replays the same match.
- **Fast.** Each decision within `DECISION_BUDGET` (100 ms) in a release build.
- **No peeking.** Only `PlayerView` and the redacted logs from `observe`.

## Checking and running

```bash
cargo test -p bots                      # legality at a full table, heads-up, and with short stacks
cargo test --release -p bots            # same, plus the 100 ms time budget
cargo run --release -p runner           # 8-bot table, 10,000 hands -> logs/default-1/
cargo run --release -p runner -- configs/duel.json   # heads-up duel -> logs/duel-1/
cd viewer && npm run dev                # browse the results
```

To test one model in isolation, copy `configs/duel.json` and set the other seat
to `"bot": "check_call"`. Change `seed` to get a different deal.

## Figures and the data behind them

The runner now records everything the reference site's exhibits show.

| Figure | Data | Where |
|---|---|---|
| Live tables: hands played, hands/sec | `hands_per_second`, `elapsed_ms` | `summary.json` |
| Leaderboard: net chips, BB/100 | `standings[].net_chips`, `bb_per_100`, `rebuys` | `summary.json` |
| Net-chips line over hands | `hands[].net` per seat, per hand | `summary.json` |
| Equity bar / analysis of one hand | `equity[]` per street (set `equity_samples`) | `hands/<n>.json` |
| Message trace: bot thinking | `actions[].think_us`, `actions[].notes` | `hands/<n>.json` |
| Opening book: lines played | `actions[]` sequences across hands | `hands/<n>.json` |
| Heads-up duel, stacks reset every hand | `reset_stacks_each_hand: true` | `configs/duel.json` |

The replay page already shows think times and notes. Viewer pages for the duel
chart, the equity bar, the message trace and the opening book are still to build.

## Ideas for improving them

Each model has been improved, and a second round made the field harder once MY-BOT
was done (RIVERRAT's calls, big blind defence for NASH, GTO-LITE and BAYES, CFR-7's
raising wars), a third taught RIVERRAT to raise its strong hands, and CFR-7 now
plays a strategy trained by self-play when heads-up. Tried and
dropped, each measured over 20 seeds: GTO-LITE bluffing only heads-up or only with
draws, or folding top pair to big bets (all worse); MY-BOT re-raising the small blind
against steals (no gain). These are the known gaps.

- **FOLDBOT:** play draws (`has_flush_draw`, `has_straight_draw`), use position, raise
  very strong hands, and stop folding the small blind heads-up.
- **RIVERRAT:** never raises before the flop, and doesn't bet draws; MY-BOT beats it
  by reading it as a caller.
- **TILT:** tune `cool_down`, which sets how long a mood lasts.
- **MONTE:** wins by playing nearly half its hands against tight bots; it has no reads,
  and MY-BOT, which adjusts to loose players, beats it by about +15 BB/100. `samples` 300
  would make it faster.
- **MY-BOT:** 1st, ahead of the trained CFR-7 by about 12 to 16 BB/100 since it raises CFR-7's light re-raises again and respects its raises after the flop; folds the small blind to most raises (about -4 BB/100).
- **BAYES:** hardly ever bluffs, because multiway pots have no single main opponent.
- **GTO-LITE:** bluffs 30% of weak hands whoever it faces, which loses to callers like
  RIVERRAT; it has no reads.
- **NASH:** push/fold charts by seat and stack size, not one list each.
- **CFR-7:** plays a trained strategy heads-up (see the main README) and its original
  equity version elsewhere; that original version still trusts its range guesses and
  pays off better hands in multiway pots. A full-table preflop strategy, more hand
  groups and more bet sizes are the next training steps.
