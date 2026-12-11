import { Swatch } from "@/components/Sheet";
import { botInfo } from "@/lib/bots";
import { chips } from "@/lib/format";

export interface HeadToHeadRow {
  name: string;
  bot: string;
  /** Chips it took from each other bot, by name. */
  wonFrom: Record<string, number>;
}

/** Net BB/100 of `a` against `b`: what it took from them minus what they took back. */
function net(a: HeadToHeadRow, b: HeadToHeadRow, bigBlind: number, hands: number): number {
  const chipsNet = (a.wonFrom[b.name] ?? 0) - (b.wonFrom[a.name] ?? 0);
  return (chipsNet / bigBlind / hands) * 100;
}

function signed(v: number): string {
  const rounded = Math.round(v * 10) / 10;
  if (rounded === 0) return "0.0";
  return `${rounded > 0 ? "+" : "−"}${Math.abs(rounded).toFixed(1)}`;
}

/**
 * Who takes chips from whom. Each cell is the row bot's net result against the column
 * bot, in big blinds per 100 hands: green when the row wins, red when it loses, deeper
 * the bigger it is. In every hand a loser's chips are shared among that hand's winners
 * in proportion to what each won.
 */
export function HeadToHead({
  rows,
  bigBlind,
  hands,
  note = true,
}: {
  rows: HeadToHeadRow[];
  bigBlind: number;
  hands: number;
  /** Show how to read it (once per page is enough). */
  note?: boolean;
}) {
  const cells = rows.map((a) => rows.map((b) => (a === b ? null : net(a, b, bigBlind, hands))));
  const largest = Math.max(1, ...cells.flat().map((v) => Math.abs(v ?? 0)));
  const shade = (v: number) => {
    const strength = Math.round(Math.min(1, Math.abs(v) / largest) * 45);
    return `color-mix(in srgb, var(${v > 0 ? "--green" : "--red"}) ${strength}%, transparent)`;
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="overflow-x-auto">
        <table className="text-left whitespace-nowrap">
          <thead className="text-muted">
            <tr>
              <th className="pr-4 font-normal">ROW VS COLUMN</th>
              {rows.map((b) => (
                <th key={b.name} className="px-2 text-right font-normal">
                  <span className="inline-flex items-center gap-1 uppercase">
                    <Swatch color={botInfo(b.bot).color} />
                    {b.name}
                  </span>
                </th>
              ))}
              <th className="pl-4 text-right font-normal" title="Net against the whole field">
                ALL
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((a, i) => {
              const total = cells[i].reduce<number>((sum, v) => sum + (v ?? 0), 0);
              return (
                <tr key={a.name} className="border-t border-faint">
                  <td className="pr-4 uppercase">
                    <span className="flex items-center gap-2">
                      <Swatch color={botInfo(a.bot).color} />
                      {a.name}
                    </span>
                  </td>
                  {rows.map((b, j) => {
                    const v = cells[i][j];
                    if (v === null) {
                      return (
                        <td key={b.name} className="px-2 text-right text-faint">
                          ·
                        </td>
                      );
                    }
                    const took = a.wonFrom[b.name] ?? 0;
                    const gave = b.wonFrom[a.name] ?? 0;
                    return (
                      <td
                        key={b.name}
                        className="px-2 text-right tabular-nums"
                        style={{ background: shade(v) }}
                        title={`${a.name} took ${chips(took)} from ${b.name} and lost ${chips(gave)} to them: ${signed(v)} BB/100`}
                      >
                        {signed(v)}
                      </td>
                    );
                  })}
                  <td className="pl-4 text-right tabular-nums">{signed(total)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {note && (
        <p className="text-muted">
          EACH CELL: THE ROW BOT&apos;S NET RESULT AGAINST THE COLUMN BOT, IN BIG BLINDS PER 100 HANDS. GREEN: THE ROW
          WINS; RED: IT LOSES; DEEPER MEANS BIGGER. IN EVERY HAND, EACH LOSER&apos;S CHIPS ARE SHARED AMONG THAT
          HAND&apos;S WINNERS IN PROPORTION TO WHAT EACH WON. ALL: THE ROW SUMMED, ITS RESULT AGAINST THE WHOLE FIELD.
          HOVER A CELL FOR THE CHIPS EACH WAY.
        </p>
      )}
    </div>
  );
}
