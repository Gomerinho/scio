import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { t } from "../shared/i18n";
import type { PlayerProfile, ProfileGame, Rank } from "../shared/memory-types";
import { rankLabel, RankSeal } from "../shared/RankSeal";
import { Portrait, PortraitName } from "../shell/Portrait";
import { GameRow, GamesSummary } from "./ProfileGames";

const gameName = (riotId: string): string => riotId.split("#")[0] ?? riotId;

function RankLine(props: { readonly queue: string; readonly rank: Rank | null }): JSX.Element {
  return (
    <div class="mt-4 flex items-start gap-3 tabular-nums">
      <RankSeal rank={props.rank} size={44} />
      <p class="min-w-0">
        <b class="block text-lg leading-tight font-semibold">{rankLabel(props.rank)}</b>
        <span class="block text-muted">{props.queue}<Show when={props.rank}>{(rank) => <>, {rank().lp} LP</>}</Show></span>
        <Show when={props.rank !== null && props.rank.wins + props.rank.losses > 0 ? props.rank : null}>
          {(rank) => <span class="block text-muted">{formatWinRate(rank().wins / (rank().wins + rank().losses))} WR</span>}
        </Show>
      </p>
    </div>
  );
}

function favorite(games: readonly ProfileGame[]): string | null {
  const counts = new Map<string, number>();
  for (const game of games) { if (game.champion !== "") { counts.set(game.champion, (counts.get(game.champion) ?? 0) + 1); } }
  return [...counts].toSorted((a, b) => b[1] - a[1])[0]?.[0] ?? null;
}

export function ProfileSheet(props: { readonly profile: PlayerProfile; readonly debriefIds: ReadonlyMap<number, number>; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  return (
    <>
      <Portrait champion={favorite(props.profile.games)}>
        {() => (
          <>
            <PortraitName name={gameName(props.profile.riotId)} />
            <RankLine queue={t("Solo/Duo")} rank={props.profile.solo} />
            <RankLine queue={t("Flex")} rank={props.profile.flex} />
          </>
        )}
      </Portrait>
      <Show when={props.profile.games.length > 0} fallback={<h2 class="text-title">{t("Aucune partie récente dans le client")}</h2>}>
        <section>
          <GamesSummary games={props.profile.games} />
          <ul class="mt-6">
            <For each={props.profile.games}>{(game) => <GameRow game={game} debriefId={props.debriefIds.get(game.gameId) ?? null} onOpen={props.onOpenDebrief} />}</For>
          </ul>
        </section>
      </Show>
    </>
  );
}

export function NamePortrait(props: { readonly riotId: string }): JSX.Element {
  return <Portrait champion={null}>{() => <PortraitName name={gameName(props.riotId)} />}</Portrait>;
}
