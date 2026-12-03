import Link from "next/link";
import { Suspense } from "react";

import { BenchmarkChart } from "@/components/BenchmarkChart";
import { PlayingStyles } from "@/components/PlayingStyles";
import { Divider, Exhibit, Swatch } from "@/components/Sheet";
import { botInfo, MODELS } from "@/lib/bots";
import { chips } from "@/lib/format";
import { listBenchmarks, listMatches } from "@/lib/logs";

export default function Home() {
  return (
    <>
      <Exhibit label="A" title="Who's winning" aside="averaged over several seeds">
        <Suspense fallback={<p className="text-muted">LOADING BENCHMARKS…</p>}>
          <Benchmarks />
        </Suspense>
      </Exhibit>

      <Divider />

      <Suspense fallback={null}>
        <Styles />
      </Suspense>

      <Exhibit label="C" title="The bots" aside="each keeps its colour on every page">
        <BotKey />
      </Exhibit>

      <Divider />

      <Exhibit label="D" title="Match logs" aside="one match each: replays and hand-by-hand detail">
        <Suspense fallback={<p className="text-muted">LOADING LOGS…</p>}>
          <MatchList />
        </Suspense>
      </Exhibit>
    </>
  );
}

async function Benchmarks() {
  const benchmarks = await listBenchmarks();

  if (benchmarks.length === 0) {
    return (
      <p className="text-muted">
        NO BENCHMARKS YET. RUN{" "}
        <span className="text-ink">cargo run --release -p runner -- configs/default.json --seeds 5</span>{" "}
        FROM THE REPO ROOT TO WRITE ONE.
      </p>
    );
  }

  return (
    <div className="flex flex-col gap-8">
      {benchmarks.map(({ id, report }) => (
        <section key={id} className="flex flex-col gap-2">
          <p className="uppercase">
            <span className="text-muted">CONFIG</span> {id} ·{" "}
            <span className="text-muted">RUNS</span> {report.seeds} × {chips(report.hands_per_run)} hands ·{" "}
            <span className="text-muted">SEEDS</span> {report.first_seed}–{report.first_seed + report.seeds - 1}
          </p>
          <BenchmarkChart bots={report.bots} />
          <p className="text-muted">
            BIG DOT: AVERAGE BB/100 (BIG BLINDS WON PER 100 HANDS). SMALL DOTS: EACH RUN. BAR: WHERE THE TRUE
            AVERAGE MOST LIKELY SITS (± 2 STANDARD ERRORS). BOTS WHOSE BARS OVERLAP CAN&apos;T BE TOLD APART
            YET; MORE SEEDS SHRINK THE BARS.
          </p>
        </section>
      ))}
    </div>
  );
}

/** How each bot plays, from the first benchmark that recorded it (many hands, every seat). */
async function Styles() {
  const benchmarks = await listBenchmarks();
  const found = benchmarks.find(({ report }) => report.bots.every((b) => b.style));
  if (!found) return null;
  const { id, report } = found;
  const rows = report.bots.map((b) => ({ name: b.name, bot: b.bot, counts: b.style! }));
  return (
    <>
      <Exhibit
        label="B"
        title="How they play"
        aside={`${id} benchmark · ${chips(report.seeds * report.hands_per_run)} hands each`}
      >
        <PlayingStyles rows={rows} />
      </Exhibit>
      <Divider />
    </>
  );
}

function BotKey() {
  return (
    <div className="grid gap-x-8 gap-y-1 sm:grid-cols-2">
      {MODELS.map((bot) => (
        <div key={bot.key} className="flex items-baseline gap-2">
          <span className="relative top-[-1px]">
            <Swatch color={bot.color} />
          </span>
          <span className="w-[10ch] flex-none uppercase">{bot.name}</span>
          <span className="text-muted">{bot.style}</span>
        </div>
      ))}
    </div>
  );
}

async function MatchList() {
  const matches = await listMatches();

  if (matches.length === 0) {
    return (
      <p className="text-muted">
        NO LOGS YET. RUN <span className="text-ink">cargo run --release -p runner</span> FROM THE
        REPO ROOT TO WRITE ONE TO <span className="text-ink">logs/</span>.
      </p>
    );
  }

  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left">
        <thead className="text-muted">
          <tr>
            <th className="pr-6 font-normal">LOG</th>
            <th className="pr-6 font-normal">FORMAT</th>
            <th className="pr-6 font-normal">SEED</th>
            <th className="pr-6 font-normal">BOTS</th>
            <th className="pr-6 text-right font-normal">HANDS</th>
            <th className="font-normal">LEADER</th>
          </tr>
        </thead>
        <tbody>
          {matches.map((m) => (
            <tr key={m.id}>
              <td className="pr-6">
                <Link href={`/tournaments/${m.id}`} className="hover:bg-warn hover:text-[#111]">
                  [{m.id.toUpperCase()}]
                </Link>
              </td>
              <td className="pr-6">{m.format}</td>
              <td className="pr-6 tabular-nums">{m.seed}</td>
              <td className="pr-6">
                <span className="flex items-center gap-1" title={m.bots.map((b) => botInfo(b).name).join(", ")}>
                  {m.bots.map((b, i) => (
                    <Swatch key={i} color={botInfo(b).color} />
                  ))}
                  <span className="ml-1 tabular-nums text-muted">{m.players}</span>
                </span>
              </td>
              <td className="pr-6 text-right tabular-nums">{chips(m.hands)}</td>
              <td className="uppercase">
                {m.finished || m.rebuy ? (
                  m.leaderBot && (
                    <span className="flex items-center gap-2">
                      <Swatch color={botInfo(m.leaderBot).color} />
                      {m.leader}
                    </span>
                  )
                ) : (
                  <span className="text-amber">STOPPED AT HAND LIMIT</span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
