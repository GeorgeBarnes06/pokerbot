// Server-side access to match logs written by the Rust runner.
//
// Each match is a folder: logs/<id>/summary.json plus logs/<id>/hands/<n>.json.

import { readdir, readFile } from "node:fs/promises";
import path from "node:path";

import type { BenchmarkReport, HandLog, MatchSummary } from "@/types/log";

/**
 * Defaults to the repo's logs/ folder, next to viewer/. Logs are read at request
 * time, so the file accesses below are excluded from build tracing.
 */
const LOGS_DIR =
  process.env.POKERBOT_LOGS_DIR ?? path.join(process.cwd(), "..", "logs");

/** Match ids are folder names; anything else could escape LOGS_DIR. */
const ID_PATTERN = /^[\w-]+$/;

export interface MatchListing {
  id: string;
  seed: number;
  players: number;
  /** Config name of each seat's bot, in seat order. */
  bots: string[];
  hands: number;
  /** "DUEL" (stacks reset each hand), "CASH" (rebuys) or "ELIMINATION". */
  format: string;
  rebuy: boolean;
  finished: boolean;
  leader: string | null;
  /** The leader's config name, for its colour. */
  leaderBot: string | null;
}

async function readJson<T>(...parts: string[]): Promise<T | null> {
  try {
    const text = await readFile(path.join(/*turbopackIgnore: true*/ LOGS_DIR, ...parts), "utf8");
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

export async function loadSummary(id: string): Promise<MatchSummary | null> {
  if (!ID_PATTERN.test(id)) return null;
  return readJson<MatchSummary>(id, "summary.json");
}

export async function loadHand(id: string, handNumber: number): Promise<HandLog | null> {
  if (!ID_PATTERN.test(id) || !Number.isSafeInteger(handNumber) || handNumber < 1) return null;
  return readJson<HandLog>(id, "hands", `${handNumber}.json`);
}

export async function listMatches(): Promise<MatchListing[]> {
  let entries: string[];
  try {
    entries = await readdir(/*turbopackIgnore: true*/ LOGS_DIR);
  } catch {
    return [];
  }

  const listings = await Promise.all(
    entries
      .filter((id) => ID_PATTERN.test(id))
      .sort()
      .map(async (id): Promise<MatchListing | null> => {
        const summary = await loadSummary(id);
        if (!summary) return null;
        return {
          id,
          seed: summary.config.seed,
          players: summary.config.players.length,
          bots: summary.config.players.map((p) => p.bot),
          hands: summary.hands.length,
          format: summary.config.reset_stacks_each_hand
            ? "DUEL"
            : summary.config.rebuy
              ? "CASH"
              : "ELIMINATION",
          rebuy: summary.config.rebuy || summary.config.reset_stacks_each_hand,
          finished: summary.finished,
          leader: summary.standings[0]?.name ?? null,
          leaderBot: summary.standings[0]?.bot ?? null,
        };
      }),
  );
  return listings.filter((listing) => listing !== null);
}

/** Benchmark reports (`logs/benchmark-<config>.json`), newest config name first. */
export async function listBenchmarks(): Promise<{ id: string; report: BenchmarkReport }[]> {
  let entries: string[];
  try {
    entries = await readdir(/*turbopackIgnore: true*/ LOGS_DIR);
  } catch {
    return [];
  }
  const reports = await Promise.all(
    entries
      .map((file) => /^benchmark-([\w-]+)\.json$/.exec(file))
      .filter((match) => match !== null)
      .sort((a, b) => a[1].localeCompare(b[1]))
      .map(async (match) => {
        const report = await readJson<BenchmarkReport>(match[0]);
        return report ? { id: match[1], report } : null;
      }),
  );
  return reports.filter((r) => r !== null);
}
