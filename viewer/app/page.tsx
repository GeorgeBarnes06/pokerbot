import Link from "next/link";
import { Suspense } from "react";

import { BenchmarkChart } from "@/components/BenchmarkChart";
import { HeadToHead } from "@/components/HeadToHead";
import { PlayingStyles } from "@/components/PlayingStyles";
import { Divider, Exhibit, Swatch } from "@/components/Sheet";
import { botInfo, MODELS } from "@/lib/bots";
import { chips } from "@/lib/format";
import { listBenchmarks, listMatches } from "@/lib/logs";

export default function Home() {
  return (
    <Suspense fallback={<p className="text-muted">LOADING BENCHMARKS…</p>}>
      <Sections />
    </Suspense>
  );
}

async function Sections() {
  // Sections are lettered in order; the style map and the head-to-head grid only appear
  // once a benchmark has recorded them.
  const benchmarks = await listBenchmarks();
  const withStyle = benchmarks.find(({ report }) => report.bots.every((b) => b.style));
  const withHeadToHead = benchmarks.filter(({ report }) => report.bots.every((b) => b.won_from));
  let letter = 0;
  const next = () => String.fromCharCode(65 + letter++);

  return (
    <>
      <Exhibit label={next()} title="Who's winning" aside="averaged over several seeds">
        <Benchmarks benchmarks={benchmarks} />
      </Exhibit>

      <Divider />

      {withStyle && (
        <>
          <Exhibit
            label={next()}
            title="How they play"
            aside={`${withStyle.id} benchmark · ${chips(withStyle.report.seeds * withStyle.report.hands_per_run)} hands each`}
          >
            <PlayingStyles rows={withStyle.report.bots.map((b) => ({ name: b.name, bot: b.bot, counts: b.style! }))} />
          </Exhibit>
          <Divider />
        </>
      )}

      {withHeadToHead.length > 0 && (
        <>
          <Exhibit label={next()} title="Who beats whom" aside="each benchmark · hover a cell for the chips">
            <div className="flex flex-col gap-8">
              {withHeadToHead.map(({ id, report }, i) => (
                <section key={id} className="flex flex-col gap-2">
                  <p className="uppercase">
                    <span className="text-muted">CONFIG</span> {id} ·{" "}
                    <span className="text-muted">HANDS</span> {chips(report.seeds * report.hands_per_run)}
                  </p>
                  <HeadToHead
                    rows={report.bots.map((b) => ({ name: b.name, bot: b.bot, wonFrom: b.won_from! }))}
                    bigBlind={report.config.blind_levels[0].big}
                    hands={report.seeds * report.hands_per_run}
                    note={i === withHeadToHead.length - 1}
                  />
                </section>
              ))}
            </div>
          </Exhibit>
          <Divider />
        </>
      )}

      <Exhibit label={next()} title="The bots" aside="each keeps its colour on every page">
        <BotKey />
      </Exhibit>

      <Divider />

      <Exhibit label={next()} title="Match logs" aside="one match each: replays and hand-by-hand detail">
        <Suspense fallback={<p className="text-muted">LOADING LOGS…</p>}>
          <MatchList />
        </Suspense>
      </Exhibit>
    </>
  );
}

function Benchmarks({ benchmarks }: { benchmarks: Awaited<ReturnType<typeof listBenchmarks>> }) {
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
