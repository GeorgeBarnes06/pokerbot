// Who each bot is: display name, one-line style, and its fixed colour.
// Colours follow the bot everywhere (never its rank), so a bot is recognisable
// across the leaderboard, the charts and the benchmark.

export interface BotInfo {
  /** Config name, as in the runner configs, e.g. "gto_lite". */
  key: string;
  name: string;
  /** How it plays, in one line. */
  style: string;
  /** CSS colour for its marks (lines, dots, bars, swatches). Never used for text. */
  color: string;
}

/** The eight models, in the runner's default seat order. */
export const MODELS: BotInfo[] = [
  { key: "cfr7", name: "CFR-7", style: "Trained by self-play (CFR) for heads-up spots; equity and regret matching otherwise" },
  { key: "nash", name: "NASH", style: "Push/fold when short; charts and balanced bluffing at one bet size" },
  { key: "monte", name: "MONTE", style: "Monte Carlo equity against likely hands, compared in expected chips" },
  { key: "tilt", name: "TILT", style: "Tight, loosened by a mood that rises with losses and cools each hand" },
  { key: "gto_lite", name: "GTO-LITE", style: "Range charts, two bet sizes, random mixing in close spots" },
  { key: "riverrat", name: "RIVERRAT", style: "Loose: calls a lot, chases draws to the river, raises only strong hands" },
  { key: "foldbot", name: "FOLDBOT", style: "Very tight: plays about 6% of hands, bets strong ones, folds the rest" },
  { key: "bayes", name: "BAYES", style: "Learns each opponent; calls loose raisers, bluffs players who fold" },
].map((bot) => ({ ...bot, color: `var(--bot-${bot.key})` }));

const OTHERS: BotInfo[] = [
  // Your own bot is drawn in ink, so it stands out from the field.
  { key: "my_bot", name: "MY-BOT", style: "Your challenger bot", color: "var(--ink)" },
  { key: "check_call", name: "CHECK-CALL", style: "Baseline: always checks or calls", color: "var(--muted)" },
];

const BY_KEY = new Map([...MODELS, ...OTHERS].map((bot) => [bot.key, bot]));

/** Info for a bot by config name; unknown bots get a neutral grey. */
export function botInfo(key: string): BotInfo {
  return BY_KEY.get(key) ?? { key, name: key.toUpperCase(), style: "", color: "var(--muted)" };
}
