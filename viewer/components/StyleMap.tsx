"use client";

import { useEffect, useRef, useState } from "react";

import { Swatch } from "@/components/Sheet";
import { botInfo } from "@/lib/bots";
import { percent, styleLabel, styleRates, styleSplit } from "@/lib/style";
import type { StyleCounts } from "@/types/log";

export interface StyleRow {
  name: string;
  bot: string;
  counts: StyleCounts;
}

const HEIGHT = 320;
const MARGIN = { top: 26, right: 16, bottom: 34, left: 46 };
const LABEL_H = 14;

/**
 * Each bot as one dot: across, how many hands it plays (tight to loose); up, how
 * often it bets or raises after the flop (passive to aggressive). The four corners
 * are the classic poker styles.
 */
export function StyleMap({ rows }: { rows: StyleRow[] }) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [hover, setHover] = useState<string | null>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    setWidth(el.getBoundingClientRect().width);
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const points = rows
    .map((r) => ({ ...r, rates: styleRates(r.counts) }))
    .filter((p) => p.rates.plays !== null && p.rates.aggression !== null);

  const split = styleSplit(points.map((p) => p.rates));
  // Axes from 0 to a round step past the largest value.
  const roundUp = (v: number) => Math.min(1, Math.ceil((v + 0.04) * 10) / 10);
  const maxX = roundUp(Math.max(0.1, ...points.map((p) => p.rates.plays!)));
  const maxY = roundUp(Math.max(0.1, ...points.map((p) => p.rates.aggression!)));
  const plotW = Math.max(1, width - MARGIN.left - MARGIN.right);
  const plotH = HEIGHT - MARGIN.top - MARGIN.bottom;
  const x = (v: number) => MARGIN.left + (v / maxX) * plotW;
  const y = (v: number) => MARGIN.top + (1 - v / maxY) * plotH;
  const ticks = (max: number) => Array.from({ length: Math.round(max * 10) + 1 }, (_, i) => i / 10).filter((t) => max <= 0.6 || (t * 10) % 2 === 0);

  // Names beside the dots. Try right, left, then above and below on each side, and take
  // the first spot that clears every dot, every name already placed and the plot edge.
  type Box = { x0: number; x1: number; y0: number; y1: number };
  const overlaps = (a: Box, b: Box) => a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
  const taken: Box[] = points.map((p) => {
    const cx = x(p.rates.plays!);
    const cy = y(p.rates.aggression!);
    return { x0: cx - 7, x1: cx + 7, y0: cy - 7, y1: cy + 7 };
  });
  const labels = points.map((p) => {
    const cx = x(p.rates.plays!);
    const cy = y(p.rates.aggression!);
    const w = p.name.length * 6.8 + 2;
    const spots = [0, -LABEL_H, LABEL_H, -2 * LABEL_H, 2 * LABEL_H].flatMap((dy) => [
      { right: true, dy },
      { right: false, dy },
    ]);
    const fits = (s: { right: boolean; dy: number }) => {
      const x0 = s.right ? cx + 10 : cx - 10 - w;
      const box = { x0, x1: x0 + w, y0: cy + s.dy - LABEL_H / 2, y1: cy + s.dy + LABEL_H / 2 };
      const inside =
        box.x0 >= MARGIN.left && box.x1 <= width - MARGIN.right && box.y0 >= MARGIN.top && box.y1 <= HEIGHT - MARGIN.bottom;
      return inside && !taken.some((t) => overlaps(t, box)) ? box : null;
    };
    const spot = spots.find((s) => fits(s)) ?? spots[0];
    const box = fits(spot);
    if (box) taken.push(box);
    return { name: p.name, x: spot.right ? cx + 10 : cx - 10, y: cy + spot.dy, anchor: spot.right ? "start" : "end" };
  });

  const hovered = points.find((p) => p.name === hover);

  return (
    <div ref={ref} className="relative">
      {width > 0 && (
        <svg width={width} height={HEIGHT} role="img" aria-label="Style map: hands played against aggression after the flop, one dot per bot; the table below has the figures" className="block">
          {/* gridlines */}
          {ticks(maxX).map((t) => (
            <g key={`x${t}`}>
              <line x1={x(t)} x2={x(t)} y1={MARGIN.top} y2={HEIGHT - MARGIN.bottom} stroke="var(--faint)" shapeRendering="crispEdges" />
              <text x={x(t)} y={HEIGHT - MARGIN.bottom + 14} textAnchor="middle" fontSize={11} fill="var(--muted)">
                {Math.round(t * 100)}%
              </text>
            </g>
          ))}
          {ticks(maxY).map((t) => (
            <g key={`y${t}`}>
              <line x1={MARGIN.left} x2={width - MARGIN.right} y1={y(t)} y2={y(t)} stroke="var(--faint)" shapeRendering="crispEdges" />
              <text x={MARGIN.left - 6} y={y(t)} dy="0.35em" textAnchor="end" fontSize={11} fill="var(--muted)">
                {Math.round(t * 100)}%
              </text>
            </g>
          ))}
          <text x={width - MARGIN.right} y={HEIGHT - 4} textAnchor="end" fontSize={11} fill="var(--muted)">
            HANDS PLAYED →
          </text>
          <text x={MARGIN.left - 6} y={10} fontSize={11} fill="var(--muted)">
            ↑ BETS AND RAISES AFTER THE FLOP
          </text>

          {/* the four styles */}
          <line x1={x(split.plays)} x2={x(split.plays)} y1={MARGIN.top} y2={HEIGHT - MARGIN.bottom} stroke="var(--gutter)" strokeDasharray="3 3" />
          <line x1={MARGIN.left} x2={width - MARGIN.right} y1={y(split.aggression)} y2={y(split.aggression)} stroke="var(--gutter)" strokeDasharray="3 3" />
          {/* each style named in its own corner of the plot */}
          {[
            { label: "TIGHT · AGGRESSIVE", lx: MARGIN.left + 4, ly: MARGIN.top + 11, anchor: "start" },
            { label: "LOOSE · AGGRESSIVE", lx: width - MARGIN.right - 4, ly: MARGIN.top + 11, anchor: "end" },
            { label: "TIGHT · PASSIVE", lx: MARGIN.left + 4, ly: HEIGHT - MARGIN.bottom - 5, anchor: "start" },
            { label: "LOOSE · PASSIVE", lx: width - MARGIN.right - 4, ly: HEIGHT - MARGIN.bottom - 5, anchor: "end" },
          ].map((q) => (
            <text key={q.label} x={q.lx} y={q.ly} textAnchor={q.anchor as "end"} fontSize={10} fill="var(--muted)" letterSpacing="0.05em">
              {q.label}
            </text>
          ))}

          {points.map((p) => (
            <circle
              key={p.name}
              cx={x(p.rates.plays!)}
              cy={y(p.rates.aggression!)}
              r={hover === p.name ? 8 : 6}
              fill={botInfo(p.bot).color}
              stroke="var(--paper)"
              strokeWidth={2}
              opacity={hover && hover !== p.name ? 0.3 : 1}
            />
          ))}
          {labels.map((l) => (
            <text
              key={l.name}
              x={l.x}
              y={l.y}
              dy="0.35em"
              textAnchor={l.anchor as "start"}
              fontSize={11}
              fill="var(--ink)"
              opacity={hover && hover !== l.name ? 0.3 : 1}
            >
              {l.name}
            </text>
          ))}
          {/* hit targets bigger than the dots */}
          {points.map((p) => (
            <circle
              key={`hit-${p.name}`}
              cx={x(p.rates.plays!)}
              cy={y(p.rates.aggression!)}
              r={16}
              fill="transparent"
              onPointerEnter={() => setHover(p.name)}
              onPointerLeave={() => setHover(null)}
            />
          ))}
        </svg>
      )}

      {hovered && (
        <div
          className="pointer-events-none absolute z-10 border border-ink bg-paper px-2 py-1 text-[12px] leading-[1.6] shadow-[2px_2px_0_var(--ink)]"
          style={{
            top: y(hovered.rates.aggression!) + 14,
            ...(x(hovered.rates.plays!) > width / 2
              ? { right: width - x(hovered.rates.plays!) + 14 }
              : { left: x(hovered.rates.plays!) + 14 }),
          }}
        >
          <div className="flex items-center gap-2 uppercase">
            <Swatch color={botInfo(hovered.bot).color} />
            {hovered.name}
            <span className="text-muted">{styleLabel(hovered.rates, split)}</span>
          </div>
          <div>
            <span className="text-muted">PLAYS</span> {percent(hovered.rates.plays)}{" "}
            <span className="text-muted">RAISES PRE</span> {percent(hovered.rates.raises)}
          </div>
          <div>
            <span className="text-muted">BETS/RAISES AFTER FLOP</span> {percent(hovered.rates.aggression)}
          </div>
          <div>
            <span className="text-muted">FOLDS TO A BET</span> {percent(hovered.rates.foldsToBet)}{" "}
            <span className="text-muted">SHOWDOWN</span> {percent(hovered.rates.showdown)}
          </div>
        </div>
      )}
    </div>
  );
}
