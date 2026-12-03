"use client";

import { useState } from "react";

import { Swatch } from "@/components/Sheet";
import { botInfo } from "@/lib/bots";
import type { BenchmarkBot } from "@/types/log";

/**
 * One row per bot: its average BB/100 (the large dot), the range the true average
 * most likely sits in (± 2 standard errors, the bar), and every run (small dots).
 * Rows are ordered by average, best first.
 */
export function BenchmarkChart({ bots }: { bots: BenchmarkBot[] }) {
  const [hover, setHover] = useState<string | null>(null);

  const spread = (b: BenchmarkBot) => 2 * (b.standard_error ?? 0);
  const values = bots.flatMap((b) => [...b.runs, b.mean_bb_per_100 - spread(b), b.mean_bb_per_100 + spread(b), 0]);
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const pad = (hi - lo) * 0.04 || 1;
  const min = lo - pad;
  const max = hi + pad;
  const pct = (v: number) => ((v - min) / (max - min)) * 100;
  const ticks = axisTicks(min, max);

  return (
    <div className="flex flex-col gap-1">
      <div className="flex text-muted">
        <span className="w-[11ch] flex-none sm:w-[14ch]" />
        <span className="relative h-[1.8em] flex-1">
          {ticks.map((t) => (
            <span
              key={t}
              className="absolute top-0 -translate-x-1/2 text-[11px] tabular-nums"
              style={{ left: `${pct(t)}%` }}
            >
              {signed(t)}
            </span>
          ))}
        </span>
        <span className="w-[7ch] flex-none text-right sm:w-[16ch]">
          <span className="text-[11px]">
            AVG<span className="hidden sm:inline"> ± 2 SE</span>
          </span>
        </span>
      </div>

      {bots.map((b) => {
        const color = botInfo(b.bot).color;
        const err = spread(b);
        const active = hover === b.name;
        return (
          <div
            key={b.name}
            className={`relative flex items-center ${active ? "bg-faint/40" : ""}`}
            onPointerEnter={() => setHover(b.name)}
            onPointerLeave={() => setHover(null)}
          >
            <span className="flex w-[11ch] flex-none items-center gap-2 uppercase sm:w-[14ch]">
              <Swatch color={color} />
              {b.name}
            </span>

            <span className="relative h-7 flex-1">
              {/* gridlines and zero */}
              {ticks.map((t) => (
                <span
                  key={t}
                  className={`absolute inset-y-0 w-px ${t === 0 ? "bg-gutter" : "bg-faint"}`}
                  style={{ left: `${pct(t)}%` }}
                />
              ))}
              {/* ± 2 standard errors */}
              {err > 0 && (
                <span
                  className="absolute top-1/2 h-[2px] -translate-y-1/2 rounded-full"
                  style={{
                    left: `${pct(b.mean_bb_per_100 - err)}%`,
                    width: `${pct(b.mean_bb_per_100 + err) - pct(b.mean_bb_per_100 - err)}%`,
                    background: color,
                  }}
                />
              )}
              {/* each run */}
              {b.runs.map((r, i) => (
                <span
                  key={i}
                  className="absolute top-1/2 size-[7px] -translate-x-1/2 -translate-y-1/2 rounded-full border bg-paper"
                  style={{ left: `${pct(r)}%`, borderColor: color }}
                />
              ))}
              {/* the average */}
              <span
                className="absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-paper"
                style={{ left: `${pct(b.mean_bb_per_100)}%`, background: color }}
              />
            </span>

            <span className="w-[7ch] flex-none text-right tabular-nums sm:w-[16ch]">
              {signed(b.mean_bb_per_100, 1)}
              <span className="hidden text-muted sm:inline"> ± {err.toFixed(1)}</span>
            </span>

            {active && (
              <div className="pointer-events-none absolute top-full right-[7ch] z-10 sm:right-[16ch] border border-ink bg-paper px-2 py-1 text-[12px] leading-[1.6] shadow-[2px_2px_0_var(--ink)]">
                <div className="uppercase">{b.name}</div>
                <div>
                  <span className="text-muted">AVERAGE</span> {signed(b.mean_bb_per_100, 1)} BB/100
                </div>
                <div>
                  <span className="text-muted">LIKELY RANGE</span> {signed(b.mean_bb_per_100 - err, 1)} to{" "}
                  {signed(b.mean_bb_per_100 + err, 1)}
                </div>
                <div>
                  <span className="text-muted">RUNS</span> {b.runs.map((r) => signed(r, 0)).join("  ")}
                </div>
                <div>
                  <span className="text-muted">AVERAGE PLACE</span> {b.average_place.toFixed(1)}
                </div>
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}

function signed(n: number, digits = 0): string {
  const text = Math.abs(n).toFixed(digits);
  return `${n > 0 && Number(text) !== 0 ? "+" : n < 0 && Number(text) !== 0 ? "−" : ""}${text}`;
}

/** Round tick values across [min, max], always including zero. */
function axisTicks(min: number, max: number): number[] {
  const raw = (max - min) / 5;
  const power = 10 ** Math.floor(Math.log10(raw || 1));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => s >= raw) ?? raw;
  const ticks: number[] = [];
  for (let t = Math.ceil(min / step) * step; t <= max; t += step) ticks.push(Math.round(t * 1000) / 1000);
  if (!ticks.includes(0) && min < 0 && max > 0) ticks.push(0);
  return ticks.sort((a, b) => a - b);
}
