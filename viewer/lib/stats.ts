// Per-bot figures for a match, worked out from summary.json alone (no hand files).

import type { MatchSummary } from "@/types/log";

export interface SeatStats {
  seat: number;
  name: string;
  bot: string;
  /** Hands where this seat won chips (any pot). */
  handsWon: number;
  /** Showdowns this seat reached, and how many of those it won. */
  showdowns: number;
  showdownsWon: number;
  /** Largest single-hand gain and loss, in chips. */
  biggestWin: number;
  biggestLoss: number;
}

export function seatStats(summary: MatchSummary): SeatStats[] {
  const stats = summary.config.players.map((p, seat) => ({
    seat,
    name: p.name,
    bot: p.bot,
    handsWon: 0,
    showdowns: 0,
    showdownsWon: 0,
    biggestWin: 0,
    biggestLoss: 0,
  }));
  for (const hand of summary.hands) {
    for (const s of stats) {
      const net = hand.net[s.seat] ?? 0;
      if (net > s.biggestWin) s.biggestWin = net;
      if (net < s.biggestLoss) s.biggestLoss = net;
    }
    for (const seat of hand.winners) stats[seat].handsWon += 1;
    if (hand.showdown) {
      for (const seat of hand.still_in ?? []) {
        stats[seat].showdowns += 1;
        if (hand.winners.includes(seat)) stats[seat].showdownsWon += 1;
      }
    }
  }
  return stats;
}

/** Running net result of every seat, in big blinds, sampled down for a line chart. */
export interface NetSeries {
  /** Hand number of each sample (the first is 0: before any hand). */
  hands: number[];
  seats: { seat: number; name: string; bot: string; net: number[] }[];
}

export function netSeries(summary: MatchSummary, maxPoints = 400): NetSeries {
  const bigBlind = summary.config.blind_levels[0].big;
  const total = summary.hands.length;
  const every = Math.max(1, Math.ceil(total / maxPoints));
  const running = summary.config.players.map(() => 0);
  const hands = [0];
  const nets = summary.config.players.map(() => [0]);

  summary.hands.forEach((hand, i) => {
    hand.net.forEach((chips, seat) => (running[seat] += chips));
    const last = i === total - 1;
    if ((i + 1) % every === 0 || last) {
      hands.push(hand.hand_number);
      running.forEach((chips, seat) => nets[seat].push(chips / bigBlind));
    }
  });

  return {
    hands,
    seats: summary.config.players.map((p, seat) => ({ seat, name: p.name, bot: p.bot, net: nets[seat] })),
  };
}
