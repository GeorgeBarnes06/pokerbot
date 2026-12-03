"use client";

import { useEffect, useMemo, useRef, useState } from "react";

import { Swatch } from "@/components/Sheet";
import { botInfo } from "@/lib/bots";
import type { NetSeries } from "@/lib/stats";

const HEIGHT = 280;
const MARGIN = { top: 22, right: 12, bottom: 26, left: 58 };

/** Running net result of every bot over the match, one line each, in big blinds. */
export function NetChart({ data }: { data: NetSeries }) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [focus, setFocus] = useState<number | null>(null); // highlighted seat
  const [hover, setHover] = useState<number | null>(null); // sample index under the pointer

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    setWidth(el.getBoundingClientRect().width); // draw now, not only after a resize
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const lastHand = data.hands[data.hands.length - 1] || 1;
  const { min, max, ticks } = useMemo(() => niceRange(data.seats.flatMap((s) => s.net)), [data]);
  const plotW = Math.max(1, width - MARGIN.left - MARGIN.right);
  const plotH = HEIGHT - MARGIN.top - MARGIN.bottom;
  const x = (hand: number) => MARGIN.left + (hand / lastHand) * plotW;
  const y = (bb: number) => MARGIN.top + ((max - bb) / (max - min || 1)) * plotH;

  // Legend order: best final result first.
  const ordered = [...data.seats].sort((a, b) => b.net[b.net.length - 1] - a.net[a.net.length - 1]);

  const onMove = (event: React.PointerEvent<SVGSVGElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    const hand = ((event.clientX - rect.left - MARGIN.left) / plotW) * lastHand;
    if (hand < 0 || hand > lastHand) return setHover(null);
    let best = 0;
    data.hands.forEach((h, i) => {
      if (Math.abs(h - hand) < Math.abs(data.hands[best] - hand)) best = i;
    });
    setHover(best);
  };

  const tooltipRows =
    hover === null ? [] : [...data.seats].sort((a, b) => b.net[hover] - a.net[hover]);
  const hoverX = hover === null ? 0 : x(data.hands[hover]);
  const tooltipLeft = hoverX > width / 2;

  return (
    <div className="flex flex-col gap-2">
      <Legend seats={ordered} focus={focus} onFocus={setFocus} />
      <div ref={ref} className="relative">
        {width > 0 && (
          <svg
            width={width}
            height={HEIGHT}
            role="img"
            aria-label="Running net big blinds of each bot over the match; exact figures are in the leaderboard"
            onPointerMove={onMove}
            onPointerLeave={() => setHover(null)}
            className="block touch-none"
          >
            <text x={MARGIN.left - 8} y={10} textAnchor="end" fontSize={11} fill="var(--muted)">
              NET BB
            </text>
            {ticks.map((t) => (
              <g key={t}>
                <line
                  x1={MARGIN.left}
                  x2={width - MARGIN.right}
                  y1={y(t)}
                  y2={y(t)}
                  stroke={t === 0 ? "var(--gutter)" : "var(--faint)"}
                  strokeWidth={1}
                  shapeRendering="crispEdges"
                />
                <text x={MARGIN.left - 8} y={y(t)} dy="0.35em" textAnchor="end" fontSize={11} fill="var(--muted)">
                  {signed(t)}
                </text>
              </g>
            ))}
            {(width < 500 ? [0, 0.5, 1] : [0, 0.25, 0.5, 0.75, 1]).map((f) => {
              const hand = Math.round(f * lastHand);
              return (
                <text
                  key={f}
                  x={x(hand)}
                  y={HEIGHT - 6}
                  textAnchor={f === 0 ? "start" : f === 1 ? "end" : "middle"}
                  fontSize={11}
                  fill="var(--muted)"
                >
                  {f === 0 ? "HAND 0" : hand.toLocaleString("en-US")}
                </text>
              );
            })}

            {data.seats.map((s) => {
              const dim = focus !== null && focus !== s.seat;
              const path = s.net.map((v, i) => `${i ? "L" : "M"}${x(data.hands[i]).toFixed(1)},${y(v).toFixed(1)}`);
              const end = s.net.length - 1;
              return (
                <g key={s.seat} opacity={dim ? 0.15 : 1}>
                  <path
                    d={path.join("")}
                    fill="none"
                    stroke={botInfo(s.bot).color}
                    strokeWidth={focus === s.seat ? 3 : 2}
                    strokeLinejoin="round"
                    strokeLinecap="round"
                  />
                  <circle
                    cx={x(data.hands[end])}
                    cy={y(s.net[end])}
                    r={4}
                    fill={botInfo(s.bot).color}
                    stroke="var(--paper)"
                    strokeWidth={2}
                  />
                </g>
              );
            })}

            {hover !== null && (
              <g pointerEvents="none">
                <line
                  x1={hoverX}
                  x2={hoverX}
                  y1={MARGIN.top}
                  y2={HEIGHT - MARGIN.bottom}
                  stroke="var(--gutter)"
                  strokeWidth={1}
                />
                {data.seats.map((s) => (
                  <circle
                    key={s.seat}
                    cx={hoverX}
                    cy={y(s.net[hover])}
                    r={4}
                    fill={botInfo(s.bot).color}
                    stroke="var(--paper)"
                    strokeWidth={2}
                    opacity={focus !== null && focus !== s.seat ? 0.15 : 1}
                  />
                ))}
              </g>
            )}
          </svg>
        )}

        {hover !== null && (
          <div
            className="pointer-events-none absolute top-2 z-10 border border-ink bg-paper px-2 py-1 text-[12px] leading-[1.6] shadow-[2px_2px_0_var(--ink)]"
            style={tooltipLeft ? { right: width - hoverX + 12 } : { left: hoverX + 12 }}
          >
            <div className="text-muted">AFTER HAND {data.hands[hover].toLocaleString("en-US")}</div>
            {tooltipRows.map((s) => (
              <div key={s.seat} className="flex items-center gap-2 whitespace-nowrap">
                <Swatch color={botInfo(s.bot).color} />
                <span className="flex-1 uppercase">{s.name}</span>
                <span className="tabular-nums">{signed(s.net[hover])} BB</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function Legend({
  seats,
  focus,
  onFocus,
}: {
  seats: NetSeries["seats"];
  focus: number | null;
  onFocus: (seat: number | null) => void;
}) {
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1" onPointerLeave={() => onFocus(null)}>
      {seats.map((s) => (
        <button
          key={s.seat}
          type="button"
          aria-pressed={focus === s.seat}
          onPointerEnter={() => onFocus(s.seat)}
          onFocus={() => onFocus(s.seat)}
          onBlur={() => onFocus(null)}
          onClick={() => onFocus(focus === s.seat ? null : s.seat)}
          className={`flex items-center gap-1.5 uppercase ${focus !== null && focus !== s.seat ? "text-muted" : ""}`}
        >
          <Swatch color={botInfo(s.bot).color} line />
          {s.name}
        </button>
      ))}
    </div>
  );
}

function signed(n: number): string {
  const rounded = Math.round(n);
  return `${rounded > 0 ? "+" : rounded < 0 ? "−" : ""}${Math.abs(rounded).toLocaleString("en-US")}`;
}

/** Axis range padded to round numbers, with about five ticks including zero. */
function niceRange(values: number[]) {
  const lo = Math.min(0, ...values);
  const hi = Math.max(0, ...values);
  const span = hi - lo || 1;
  const raw = span / 5;
  const power = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => s >= raw) ?? raw;
  const min = Math.floor(lo / step) * step;
  const max = Math.ceil(hi / step) * step;
  const ticks: number[] = [];
  for (let t = min; t <= max + step / 2; t += step) ticks.push(Math.round(t * 1000) / 1000);
  return { min, max, ticks };
}
