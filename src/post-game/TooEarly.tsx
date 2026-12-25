import { For, Show, type JSX } from "solid-js";

import { formatGamesCount } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { StatGroup, WinRate } from "../shared/memory-types";
import { ImportGames } from "./EmptyHistory";
import { dayLabel, gamesIn, MatchRow } from "./MatchList";
import { count, FIRST_PERCENT_GAMES, gamesOf, winsOf } from "./RateChart";

const RECENT_GAMES = 5;

export function TooEarly(props: { readonly group: StatGroup; readonly aram: boolean; readonly memory: Memory; readonly clientOpen: boolean; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  const games = (): number => gamesOf(props.group.champions);
  const closest = (): WinRate | undefined => props.group.champions[0];
  return (
    <>
      <section>
        <h2 class="text-title text-balance">{count(winsOf(props.group.champions), "victoire")} {t("sur")} {games()}, {t("trop tôt pour un pourcentage")}</h2>
        <div class="mt-4"><ImportGames memory={props.memory} clientOpen={props.clientOpen} /></div>
        <ul class="mt-6"><For each={gamesIn(props.memory.matches(), props.aram).slice(0, RECENT_GAMES)}>{(match) => <MatchRow match={match} when={dayLabel(match.endedAtMs, new Date())} onSelect={() => { props.onOpenDebrief(match.id); }} />}</For></ul>
      </section>
      <Show when={closest()}>
        {(row) => (
          <section class="flex items-center gap-6">
            <GameIcon src={championIconUrl(row().champion)} label={row().champion} size={44} round />
            <div>
              <h2 class="text-lg font-semibold">{t("Encore")} {formatGamesCount(FIRST_PERCENT_GAMES - row().games)} {t("avec")} {row().champion} {t("pour son premier pourcentage")}</h2>
              <div class="mt-2 flex gap-1" role="img" aria-label={`${String(row().games)} ${t("sur")} ${String(FIRST_PERCENT_GAMES)}`}>
                <For each={Array.from({ length: FIRST_PERCENT_GAMES }, (_, index) => index < row().games)}>
                  {(played) => <span class="h-2 w-8" classList={{ "bg-base-content": played, "bg-base-300": !played }} />}
                </For>
              </div>
            </div>
          </section>
        )}
      </Show>
    </>
  );
}
