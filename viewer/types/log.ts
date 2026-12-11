// Mirrors the JSON the Rust runner writes to logs/<match>/ (see crates/engine/src/log.rs
// and crates/runner/src/tournament.rs). Keep in sync when those structs change.

export type Rank =
  | "two"
  | "three"
  | "four"
  | "five"
  | "six"
  | "seven"
  | "eight"
  | "nine"
  | "ten"
  | "jack"
  | "queen"
  | "king"
  | "ace";

export type Suit = "clubs" | "diamonds" | "hearts" | "spades";

export interface Card {
  rank: Rank;
  suit: Suit;
}

export type Street = "preflop" | "flop" | "turn" | "river" | "showdown";

/** Unit variants serialize as strings; `Raise { to }` as `{ raise: { to } }`. */
export type Action = "fold" | "check" | "call" | { raise: { to: number } };

export interface Blinds {
  small: number;
  big: number;
  ante: number;
}

export interface ActionRecord {
  street: Street;
  seat: number;
  action: Action;
  /** Chips this action put into the pot. */
  amount: number;
  /** What the bot asked for, when it was illegal and replaced. */
  rejected?: Action;
  /** How long the bot took to decide, in microseconds. */
  think_us: number;
  /** The bot's own explanation of this action, if it gave one. */
  notes?: string[];
}

/** Each live player's share of the pot at the start of a street, every hand known. */
export interface StreetEquity {
  street: Street;
  seats: { seat: number; equity: number }[];
}

export interface SeatStart {
  seat: number;
  name: string;
  /** Stack before antes and blinds. */
  stack: number;
  hole_cards: [Card, Card] | null;
  /** Antes and blinds posted before any action. */
  posted: number;
}

export type HandCategory =
  | "high_card"
  | "one_pair"
  | "two_pair"
  | "three_of_a_kind"
  | "straight"
  | "flush"
  | "full_house"
  | "four_of_a_kind"
  | "straight_flush";

export interface HandValue {
  category: HandCategory;
  kickers: number[];
}

export interface ShownHand {
  seat: number;
  value: HandValue;
}

export interface PotAward {
  amount: number;
  winners: number[];
}

export interface UncalledBet {
  seat: number;
  amount: number;
}

export interface HandResult {
  uncalled_bet: UncalledBet | null;
  shown: ShownHand[];
  awards: PotAward[];
}

export interface HandLog {
  hand_number: number;
  seed: number;
  button: number;
  blinds: Blinds;
  seats: SeatStart[];
  actions: ActionRecord[];
  board: Card[];
  result: HandResult;
  /** Every seat's stack after the payout, indexed by seat. */
  final_stacks: number[];
  /** Present when the match was run with `equity_samples` > 0. */
  equity?: StreetEquity[];
}

export interface PlayerConfig {
  name: string;
  bot: string;
}

export interface TournamentConfig {
  seed: number;
  starting_stack: number;
  hands_per_level: number;
  blind_levels: Blinds[];
  max_hands: number;
  /** Cash format: short stacks are topped back up and nobody is eliminated. */
  rebuy: boolean;
  /** Duel format: every stack goes back to the start before each hand. */
  reset_stacks_each_hand: boolean;
  /** Random run-outs per street used for `HandLog.equity` (0 = not recorded). */
  equity_samples: number;
  players: PlayerConfig[];
}

export interface Standing {
  place: number;
  seat: number;
  name: string;
  bot: string;
  final_stack: number;
  rebuys: number;
  /** Final stack minus the starting stack and every top-up. */
  net_chips: number;
  bb_per_100: number;
  busted_on_hand: number | null;
}

/** One line per hand in `summary.json`. */
export interface HandSummary {
  hand_number: number;
  blinds: Blinds;
  pot: number;
  winners: number[];
  showdown: boolean;
  /** Chips each seat won (+) or lost (−) this hand, indexed by seat. */
  net: number[];
  /** Seats that never folded, i.e. still in at the end. */
  still_in: number[];
  /** Community cards dealt (0, 3, 4 or 5). */
  board_cards: number;
}

/** `logs/<match>/summary.json`; each hand is in `hands/<n>.json`. */
export interface MatchSummary {
  config: TournamentConfig;
  finished: boolean;
  standings: Standing[];
  elapsed_ms: number;
  hands_per_second: number;
  /** How each seat played, indexed by seat. Missing in logs written before it existed. */
  styles?: StyleCounts[];
  /** Chips each seat took from each other seat: `won_from[winner][loser]`. Missing in older logs. */
  won_from?: number[][];
  hands: HandSummary[];
}

/** Counts of how a bot played (mirrors runner/src/style.rs). */
export interface StyleCounts {
  hands: number;
  /** Hands where it called or raised before the flop (blinds don't count). */
  voluntary: number;
  preflop_raise: number;
  saw_flop: number;
  /** Of the hands it saw a flop in, how many reached a showdown with it. */
  showdown: number;
  postflop_actions: number;
  postflop_aggressive: number;
  faced_bet: number;
  folded_to_bet: number;
}

/** One bot's averages in a benchmark report. */
export interface BenchmarkBot {
  name: string;
  bot: string;
  mean_bb_per_100: number;
  /** Standard error of the mean; null with a single run. */
  standard_error: number | null;
  worst: number;
  best: number;
  average_place: number;
  /** BB/100 in each run, in seed order. */
  runs: number[];
  /** How it played, summed over every run. */
  style?: StyleCounts;
  /** Chips it took from each other bot, by name, summed over every run. Missing in older reports. */
  won_from?: Record<string, number>;
}

/** `logs/benchmark-<config>.json`, written by `runner -- <config> --seeds N`. */
export interface BenchmarkReport {
  config: TournamentConfig;
  seeds: number;
  first_seed: number;
  hands_per_run: number;
  /** Best average first. */
  bots: BenchmarkBot[];
}
