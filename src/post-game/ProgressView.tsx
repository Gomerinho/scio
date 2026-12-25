import { createSignal, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { StatGroup, WinRate } from "../shared/memory-types";
import { ModeSwitch } from "../shared/SegmentedControl";
import { ChampionPortrait, Settled } from "./ProgressParts";
import { FIRST_PERCENT_GAMES, gamesOf, winsOf } from "./RateChart";
import { RestingPortrait } from "./StateCard";
import { TooEarly } from "./TooEarly";

const safest = (rows: readonly WinRate[]): readonly WinRate[] => rows.toSorted((a, b) => b.lowPct - a.lowPct || b.games - a.games);

export function ProgressView(props: { readonly memory: Memory; readonly clientOpen: boolean; readonly champion: string | null; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  const [picked, setPicked] = createSignal<boolean | null>(null);
  const aram = (): boolean => picked() ?? gamesOf(props.memory.stats().aram.champions) > gamesOf(props.memory.stats().rift.champions);
  const group = (): StatGroup => (aram() ? props.memory.stats().aram : props.memory.stats().rift);
  const games = (): number => gamesOf(group().champions);
  const rows = (): readonly WinRate[] => safest(group().champions.filter((row) => row.games >= FIRST_PERCENT_GAMES));
  const face = (): WinRate | undefined => rows()[0] ?? group().champions[0];
  return (
    <div class="@container space-y-12">
      <Show when={face()} fallback={<RestingPortrait champion={props.champion} />}>{(row) => <ChampionPortrait row={row()} />}</Show>
      <div class="space-y-6">
        <div class="flex min-h-9 items-center justify-between gap-4 pt-2">
          <p class="text-lg">
            <Show when={rows().length > 0} fallback={games() === 0 ? t("Aucune partie enregistrée dans ce mode") : ""}>
              {formatPercent(winsOf(group().champions) / games())} WR {t("sur")} {formatGamesCount(games())}
            </Show>
          </p>
          <ModeSwitch aram={aram()} onChange={(next) => { setPicked(next); }} />
        </div>
        <div class="space-y-12">
          <Show
            when={rows().length > 0}
            fallback={<Show when={games() > 0}><TooEarly group={group()} aram={aram()} memory={props.memory} clientOpen={props.clientOpen} onOpenDebrief={props.onOpenDebrief} /></Show>}
          >
            <Settled group={group()} rows={rows()} />
          </Show>
        </div>
      </div>
    </div>
  );
}
