# Viewer

A Next.js app that browses the matches the Rust runner writes to `../logs/`: live
tables, the leaderboard, a paged hand list, and hand replays with each bot's notes
and think times.

```bash
npm install
npm run dev        # http://localhost:3000
```

Logs are read from the repo's `logs/` folder at request time, so a match that's
still running shows up as it plays. Set `POKERBOT_LOGS_DIR` to read them from
somewhere else.

| Path | Shows |
|---|---|
| `/` | Every match in `logs/` |
| `/tournaments/<id>` | One match: tables, leaderboard, hand list |
| `/tournaments/<id>/hands/<n>` | One hand replayed, with notes and think times |

Checks: `npx tsc --noEmit` and `npm run lint`. See the [root README](../README.md)
for the engine, the bots and the match configs.
