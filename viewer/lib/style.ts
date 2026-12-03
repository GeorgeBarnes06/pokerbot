// Turns a bot's style counts into the usual poker percentages, and a plain label.

import type { StyleCounts } from "@/types/log";

export interface StyleRates {
  /** Share of hands it chose to play (called or raised before the flop). "VPIP". */
  plays: number | null;
  /** Share of hands it raised before the flop. "PFR". */
  raises: number | null;
  /** Share of its actions after the flop that were bets or raises. */
  aggression: number | null;
  /** Share of bets faced after the flop that it folded to. */
  foldsToBet: number | null;
  /** Share of flops seen that it took to a showdown. */
  showdown: number | null;
}

const ratio = (part: number, whole: number) => (whole > 0 ? part / whole : null);

export function styleRates(c: StyleCounts): StyleRates {
  return {
    plays: ratio(c.voluntary, c.hands),
    raises: ratio(c.preflop_raise, c.hands),
    aggression: ratio(c.postflop_aggressive, c.postflop_actions),
    foldsToBet: ratio(c.folded_to_bet, c.faced_bet),
    showdown: ratio(c.showdown, c.saw_flop),
  };
}

/**
 * Where to split tight from loose and passive from aggressive: the middle of the
 * field. How many hands is "loose" depends on the table (heads-up, nearly every hand
 * is playable), so each bot is judged against the others it played.
 */
export interface StyleSplit {
  plays: number;
  aggression: number;
}

export function styleSplit(all: StyleRates[]): StyleSplit {
  const median = (values: number[]) => {
    const sorted = [...values].sort((a, b) => a - b);
    const mid = sorted.length / 2;
    return sorted.length === 0 ? 0 : sorted.length % 2 ? sorted[Math.floor(mid)] : (sorted[mid - 1] + sorted[mid]) / 2;
  };
  return {
    plays: median(all.flatMap((r) => (r.plays === null ? [] : [r.plays]))),
    aggression: median(all.flatMap((r) => (r.aggression === null ? [] : [r.aggression]))),
  };
}

/** "TIGHT · AGGRESSIVE" and so on, compared with the rest of the field. */
export function styleLabel(r: StyleRates, split: StyleSplit): string {
  if (r.plays === null || r.aggression === null) return "—";
  return `${r.plays > split.plays ? "LOOSE" : "TIGHT"} · ${r.aggression > split.aggression ? "AGGRESSIVE" : "PASSIVE"}`;
}

export function percent(value: number | null): string {
  return value === null ? "—" : `${Math.round(value * 100)}%`;
}
