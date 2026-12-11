import Link from "next/link";
import { notFound } from "next/navigation";
import { Suspense } from "react";

import { HeadToHead } from "@/components/HeadToHead";
import { LiveTables } from "@/components/LiveTables";
import { NetChart } from "@/components/NetChart";
import { PlayingStyles } from "@/components/PlayingStyles";
import { BracketLink, Divider, Exhibit, Stat, Swatch } from "@/components/Sheet";
import { botInfo } from "@/lib/bots";
import { chips, signedChips } from "@/lib/format";
import { gridData } from "@/lib/grid";
import { loadHand, loadSummary } from "@/lib/logs";
import { netSeries, seatStats, type SeatStats } from "@/lib/stats";
import type { MatchSummary, Standing } from "@/types/log";

const HANDS_PER_PAGE = 100;

export default function MatchPage({ params, searchParams }: PageProps<"/tournaments/[id]">) {
  return (
    <Suspense fallback={<p className="text-muted">LOADING MATCH…</p>}>
      {Promise.all([params, searchParams]).then(([{ id }, query]) => (
        <Match id={id} page={Number(query.page ?? 1)} />
      ))}
    </Suspense>
  );
}

async function Match({ id, page }: { id: string; page: number }) {
  const [summary, firstHand] = await Promise.all([loadSummary(id), loadHand(id, 1)]);
  if (!summary || !firstHand) notFound();

  const { config } = summary;
  const blinds = config.blind_levels[0];
  const cash = config.rebuy || config.reset_stacks_each_hand;
  const fixedBlinds = config.blind_levels.length === 1;
  const showdowns = summary.hands.filter((h) => h.showdown).length;
  const styles = summary.styles;
  const wonFrom = summary.won_from;
  // Sections are lettered in order; some only appear for some matches.
  let letter = 0;
  const next = () => String.fromCharCode(65 + letter++);

  return (
    <>
      <div className="flex flex-col gap-1">
        <div className="flex flex-wrap justify-between gap-x-4">
          <h1 className="font-normal uppercase">{id}</h1>
          <BracketLink href={`/tournaments/${id}/hands/1`}>Replay one hand</BracketLink>
        </div>
        <p className="uppercase">
          {config.players.length} bots, no-limit hold&apos;em, blinds {chips(blinds.small)}/
          {chips(blinds.big)}
          {fixedBlinds ? "" : " rising"},{" "}
          {config.reset_stacks_each_hand
            ? `stacks reset to ${chips(config.starting_stack)} every hand`
            : config.rebuy
              ? "rebuys"
              : "elimination"}
        </p>
        <div className="flex flex-wrap gap-x-6">
          <Stat label="SEED" value={config.seed} />
          <Stat label="STACKS" value={chips(config.starting_stack)} />
          <Stat label="HANDS" value={chips(summary.hands.length)} />
          <Stat label="SHOWDOWNS" value={chips(showdowns)} />
          <Stat label="HANDS/SEC" value={chips(Math.round(summary.hands_per_second))} />
          {!summary.finished && <span className="text-amber">STOPPED AT HAND LIMIT</span>}
        </div>
      </div>

      <Divider />

      <Exhibit
        label={next()}
        title={cash ? "Leaderboard" : "Final standings"}
        aside={cash ? "ranked by net chips" : "ranked by finish"}
      >
        <Standings summary={summary} id={id} />
      </Exhibit>

      {styles && styles.length === config.players.length && (
        <>
          <Divider />
          <Exhibit label={next()} title="How each bot played" aside="hover a dot for its figures">
            <PlayingStyles
              rows={summary.standings.map((s) => ({ name: s.name, bot: s.bot, counts: styles[s.seat] }))}
            />
          </Exhibit>
        </>
      )}

      {wonFrom && wonFrom.length === config.players.length && (
        <>
          <Divider />
          <Exhibit label={next()} title="Who beat whom" aside="hover a cell for the chips">
            <HeadToHead
              rows={summary.standings.map((s) => ({
                name: s.name,
                bot: s.bot,
                wonFrom: Object.fromEntries(summary.standings.map((o) => [o.name, wonFrom[s.seat][o.seat]])),
              }))}
              bigBlind={blinds.big}
              hands={summary.hands.length}
            />
          </Exhibit>
        </>
      )}

      {cash && (
        <>
          <Divider />
          <Exhibit label={next()} title="Net result over the match" aside="hover for exact figures">
            <NetChart data={netSeries(summary)} />
            <p className="text-muted">
              EACH LINE IS ONE BOT&apos;S RUNNING TOTAL IN BIG BLINDS. A STEADY CLIMB IS SKILL; ONE BIG JUMP IS
              OFTEN A SINGLE LUCKY POT. ONE MATCH IS NOISY: COMPARE BOTS ON THE HOME PAGE&apos;S BENCHMARK.
            </p>
          </Exhibit>
        </>
      )}

      <Divider />

      <Exhibit label={next()} title="Live tables">
        <LiveTables
          matchId={id}
          totalHands={summary.hands.length}
          tableSize={config.players.length}
          playerCount={config.players.length}
          bots={config.players.map((p) => p.bot)}
          handsPerSecond={summary.hands_per_second}
          grid={gridData(summary)}
          initialHand={firstHand}
          autoplay
          syncUrl={false}
        />
      </Exhibit>

      <Divider />

      <Exhibit label={next()} title="Every hand" aside={`${chips(summary.hands.length)} hands`}>
        <HandTable summary={summary} id={id} page={page} />
      </Exhibit>
    </>
  );
}

function Standings({ summary, id }: { summary: MatchSummary; id: string }) {
  const cash = summary.config.rebuy || summary.config.reset_stacks_each_hand;
  const stats = new Map(seatStats(summary).map((s) => [s.seat, s]));
  const bigBlind = summary.config.blind_levels[0].big;
  const widest = Math.max(1, ...summary.standings.map((s) => Math.abs(s.bb_per_100)));

  return (
    <div className="flex flex-col gap-2">
      <div className="overflow-x-auto">
        <table className="w-full text-left whitespace-nowrap">
          <thead className="text-muted">
            <tr>
              <th className="pr-4 font-normal">#</th>
              <th className="pr-6 font-normal">BOT</th>
              {cash ? (
                <>
                  <th className="pr-4 text-right font-normal">BB/100</th>
                  <th className="pr-6 font-normal">
                    <span className="sr-only">BB/100 bar</span>
                  </th>
                  <th className="pr-6 text-right font-normal">NET CHIPS</th>
                  <th className="pr-6 text-right font-normal">REBUYS</th>
                  <th className="pr-6 text-right font-normal" title="Share of showdowns reached that it won">
                    SHOWDOWNS WON
                  </th>
                  <th className="text-right font-normal" title="Largest single-hand win and loss, in big blinds">
                    BEST / WORST HAND
                  </th>
                </>
              ) : (
                <>
                  <th className="pr-6 text-right font-normal">CHIPS</th>
                  <th className="text-right font-normal">OUT ON HAND</th>
                </>
              )}
            </tr>
          </thead>
          <tbody>
            {summary.standings.map((s) => (
              <tr key={s.seat} className="border-t border-faint">
                <td className="pr-4 tabular-nums">{s.place}</td>
                <td className="pr-6 whitespace-nowrap uppercase">
                  <span className="flex items-center gap-2">
                    <Swatch color={botInfo(s.bot).color} />
                    {s.name}
                  </span>
                </td>
                {cash ? (
                  <CashColumns standing={s} stats={stats.get(s.seat)} widest={widest} bigBlind={bigBlind} />
                ) : (
                  <>
                    <td className="pr-6 text-right tabular-nums">{chips(s.final_stack)}</td>
                    <td className="text-right tabular-nums">
                      {s.busted_on_hand === null ? (
                        "—"
                      ) : (
                        <Link
                          href={`/tournaments/${id}/hands/${s.busted_on_hand}`}
                          className="hover:bg-warn hover:text-[#111]"
                        >
                          [{s.busted_on_hand}]
                        </Link>
                      )}
                    </td>
                  </>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {cash && (
        <p className="text-muted">
          BB/100: BIG BLINDS WON PER 100 HANDS, THE MAIN SCORE. ABOVE ZERO MAKES MONEY. REBUYS: TIMES IT WENT
          BROKE AND WAS TOPPED UP.
        </p>
      )}
    </div>
  );
}

function CashColumns({
  standing: s,
  stats,
  widest,
  bigBlind,
}: {
  standing: Standing;
  stats: SeatStats | undefined;
  widest: number;
  bigBlind: number;
}) {
  const share = Math.abs(s.bb_per_100) / widest; // 0–1 of half the bar track
  const showdownRate = stats && stats.showdowns > 0 ? stats.showdownsWon / stats.showdowns : null;
  return (
    <>
      <td className="pr-4 text-right tabular-nums">
        {s.bb_per_100 > 0 ? "+" : s.bb_per_100 < 0 ? "−" : ""}
        {Math.abs(s.bb_per_100).toFixed(1)}
      </td>
      <td className="pr-6">
        {/* Bars grow left (losing) or right (winning) from a centre line at zero. */}
        <span aria-hidden className="relative block h-3 w-[18ch]">
          <span className="absolute inset-y-[-3px] left-1/2 w-px bg-gutter" />
          <span
            className={`absolute inset-y-0 ${s.bb_per_100 >= 0 ? "left-1/2 rounded-r" : "right-1/2 rounded-l"}`}
            style={{ width: `${share * 50}%`, background: botInfo(s.bot).color }}
          />
        </span>
      </td>
      <td className="pr-6 text-right tabular-nums">{signedChips(s.net_chips)}</td>
      <td className="pr-6 text-right tabular-nums">{s.rebuys}</td>
      <td className="pr-6 text-right tabular-nums">
        {showdownRate === null ? "—" : `${Math.round(showdownRate * 100)}%`}
        {stats && <span className="text-muted"> of {chips(stats.showdowns)}</span>}
      </td>
      <td className="text-right whitespace-nowrap tabular-nums">
        {stats ? (
          <>
            +{chips(Math.round(stats.biggestWin / bigBlind))}
            <span className="text-muted"> / </span>−{chips(Math.round(-stats.biggestLoss / bigBlind))} BB
          </>
        ) : (
          "—"
        )}
      </td>
    </>
  );
}

function HandTable({ summary, id, page }: { summary: MatchSummary; id: string; page: number }) {
  const pages = Math.max(1, Math.ceil(summary.hands.length / HANDS_PER_PAGE));
  const current = Number.isInteger(page) ? Math.min(Math.max(page, 1), pages) : 1;
  const start = (current - 1) * HANDS_PER_PAGE;
  const rows = summary.hands.slice(start, start + HANDS_PER_PAGE);
  const players = summary.config.players;
  const pageHref = (n: number) => `/tournaments/${id}?page=${n}`;

  const pager = (
    <div className="flex flex-wrap items-center justify-between gap-x-4">
      <span className="flex gap-3">
        {current > 1 ? <BracketLink href={pageHref(1)}>|&lt;</BracketLink> : <span className="text-faint">[|&lt;]</span>}
        {current > 1 ? <BracketLink href={pageHref(current - 1)}>&lt;</BracketLink> : <span className="text-faint">[&lt;]</span>}
        {current < pages ? <BracketLink href={pageHref(current + 1)}>&gt;</BracketLink> : <span className="text-faint">[&gt;]</span>}
        {current < pages ? <BracketLink href={pageHref(pages)}>&gt;|</BracketLink> : <span className="text-faint">[&gt;|]</span>}
      </span>
      <span className="text-muted">
        HANDS {chips(start + 1)}–{chips(start + rows.length)} · PAGE {current}/{pages}
      </span>
    </div>
  );

  return (
    <div className="flex flex-col gap-2">
      {pager}
      <div className="overflow-x-auto">
        <table className="w-full text-left">
          <thead className="text-muted">
            <tr>
              <th className="pr-6 font-normal">HAND</th>
              <th className="pr-6 font-normal">BLINDS</th>
              <th className="pr-6 text-right font-normal">POT</th>
              <th className="pr-6 font-normal">WON BY</th>
              <th className="font-normal">ENDED</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((hand) => (
              <tr key={hand.hand_number}>
                <td className="pr-6 tabular-nums">
                  <Link
                    href={`/tournaments/${id}/hands/${hand.hand_number}`}
                    className="hover:bg-warn hover:text-[#111]"
                  >
                    [{String(hand.hand_number).padStart(5, "0")}]
                  </Link>
                </td>
                <td className="pr-6 whitespace-nowrap tabular-nums">
                  {chips(hand.blinds.small)}/{chips(hand.blinds.big)}
                  {hand.blinds.ante > 0 && <span className="text-muted"> +{chips(hand.blinds.ante)}</span>}
                </td>
                <td className="pr-6 text-right tabular-nums">{chips(hand.pot)}</td>
                <td className="pr-6 whitespace-nowrap uppercase">
                  <span className="flex flex-wrap items-center gap-x-3">
                    {hand.winners.map((seat) => (
                      <span key={seat} className="flex items-center gap-2">
                        <Swatch color={botInfo(players[seat].bot).color} />
                        {players[seat].name}
                      </span>
                    ))}
                  </span>
                </td>
                <td className={hand.showdown ? "" : "text-muted"}>
                  {hand.showdown ? "SHOWDOWN" : "FOLDS"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {pager}
    </div>
  );
}
