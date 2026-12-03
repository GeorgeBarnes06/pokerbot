import { Swatch } from "@/components/Sheet";
import { StyleMap, type StyleRow } from "@/components/StyleMap";
import { botInfo } from "@/lib/bots";
import { percent, styleLabel, styleRates, styleSplit } from "@/lib/style";

/** The style map, the same figures as a table, and how to read them. */
export function PlayingStyles({ rows }: { rows: StyleRow[] }) {
  const split = styleSplit(rows.map((r) => styleRates(r.counts)));
  return (
    <div className="flex flex-col gap-3">
      <StyleMap rows={rows} />
      <div className="overflow-x-auto">
        <table className="w-full text-left whitespace-nowrap">
          <thead className="text-muted">
            <tr>
              <th className="pr-6 font-normal">BOT</th>
              <th className="pr-6 font-normal" title="Compared with the other bots in this field">
                STYLE VS FIELD
              </th>
              <th className="pr-6 text-right font-normal" title="Hands it chose to play: called or raised before the flop (VPIP)">
                PLAYS
              </th>
              <th className="pr-6 text-right font-normal" title="Hands it raised before the flop (PFR)">
                RAISES PRE
              </th>
              <th className="pr-6 text-right font-normal" title="Share of its actions after the flop that were bets or raises">
                AGGRESSION
              </th>
              <th className="pr-6 text-right font-normal" title="Share of bets faced after the flop that it folded to">
                FOLDS TO BET
              </th>
              <th className="text-right font-normal" title="Share of flops it saw that it took to a showdown">
                SHOWDOWN
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => {
              const rates = styleRates(r.counts);
              return (
                <tr key={r.name} className="border-t border-faint">
                  <td className="pr-6 uppercase">
                    <span className="flex items-center gap-2">
                      <Swatch color={botInfo(r.bot).color} />
                      {r.name}
                    </span>
                  </td>
                  <td className="pr-6 text-muted">{styleLabel(rates, split)}</td>
                  <td className="pr-6 text-right tabular-nums">{percent(rates.plays)}</td>
                  <td className="pr-6 text-right tabular-nums">{percent(rates.raises)}</td>
                  <td className="pr-6 text-right tabular-nums">{percent(rates.aggression)}</td>
                  <td className="pr-6 text-right tabular-nums">{percent(rates.foldsToBet)}</td>
                  <td className="text-right tabular-nums">{percent(rates.showdown)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="text-muted">
        PLAYS: HANDS IT CHOSE TO PUT CHIPS IN BEFORE THE FLOP. RAISES PRE: HANDS IT RAISED BEFORE THE FLOP.
        AGGRESSION: SHARE OF ITS ACTIONS AFTER THE FLOP THAT WERE BETS OR RAISES. FOLDS TO BET: HOW OFTEN IT
        GIVES UP WHEN BET INTO. SHOWDOWN: HOW OFTEN A FLOP IT SEES ENDS IN A SHOWDOWN. WINNING PLAYERS ARE
        USUALLY TIGHT AND AGGRESSIVE. THE DASHED LINES SPLIT THE MAP AT THE MIDDLE OF THE FIELD, SO
        TIGHT AND LOOSE MEAN TIGHTER OR LOOSER THAN THE OTHER BOTS HERE.
      </p>
    </div>
  );
}
