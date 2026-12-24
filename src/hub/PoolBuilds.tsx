import { For, Show, type JSX } from "solid-js";

import { formatGamesCount } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { BuildReview, ChampionBuilds, WinningDetour } from "../shared/memory-types";

const MAX_ROWS = 6;

function shownChampions(pool: readonly string[], review: BuildReview): readonly string[] {
  const names = pool.length > 0 ? pool : review.champions.map((row) => row.champion);
  return [...new Set(names)].slice(0, MAX_ROWS);
}

function findBuilds(review: BuildReview, champion: string): ChampionBuilds | null {
  return review.champions.find((row) => row.champion.toLowerCase() === champion.toLowerCase()) ?? null;
}

function BuildRow(props: { readonly champion: string; readonly builds: ChampionBuilds; readonly onOpen: () => void }): JSX.Element {
  return (
    <li>
      <button
        type="button" class="-mx-2 grid w-[calc(100%+16px)] grid-cols-[44px_120px_minmax(0,1fr)_auto] items-center gap-4 rounded-sm px-2 py-2 text-left hover:bg-panel"
        onClick={() => { props.onOpen(); }}
      >
        <GameIcon src={championIconUrl(props.champion)} label={props.champion} size={44} round />
        <span class="min-w-0">
          <span class="block truncate font-semibold">{props.champion}</span>
          <span class="block text-xs text-muted">{formatGamesCount(props.builds.games)}</span>
        </span>
        <Show when={props.builds.best} fallback={<span class="col-span-2 text-muted">{t("Pas encore assez de parties")}</span>}>
          {(best) => (
            <>
              <span class="flex gap-1"><For each={best().items}>{(id, index) => <ItemIcon id={id} name={best().names[index()] ?? ""} size={32} radius={4} />}</For></span>
              <span>{best().wins} {best().wins > 1 ? t("victoires") : t("victoire")} {t("sur")} {best().games}</span>
            </>
          )}
        </Show>
      </button>
    </li>
  );
}

function detourText(detour: WinningDetour): string {
  return `${t("Ton écart qui gagne :")} ${detour.item} ${t("sur")} ${detour.champion}, ${String(detour.wins)} ${t("victoires sur")} ${String(detour.games)}, ${t("hors du plan Scio.")}`;
}

export function PoolBuilds(props: {
  readonly pool: readonly string[];
  readonly review: BuildReview;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenChampions: () => void;
}): JSX.Element {
  const champions = (): readonly string[] => shownChampions(props.pool, props.review);
  const played = (): readonly { readonly champion: string; readonly builds: ChampionBuilds }[] =>
    champions().flatMap((champion) => {
      const builds = findBuilds(props.review, champion);
      return builds !== null && builds.games > 0 ? [{ champion, builds }] : [];
    });
  const unplayed = (): readonly string[] => champions().filter((champion) => !played().some((row) => row.champion === champion));
  return (
    <section>
      <h2 class="text-lg font-semibold">{t("Tes builds qui gagnent")}</h2>
      <Show
        when={champions().length > 0}
        fallback={
          <p class="mt-1 text-muted">
            {t("Ajoute des champions à ton pool pour suivre leurs builds.")}{" "}
            <button type="button" class="font-semibold text-base-content underline decoration-muted underline-offset-4" onClick={() => { props.onOpenChampions(); }}>{t("Champions")}</button>
          </p>
        }
      >
        <Show when={props.review.detour}>{(detour) => <p class="mt-1 text-muted">{detourText(detour())}</p>}</Show>
        <ul class="mt-4"><For each={played()}>{(row) => <BuildRow champion={row.champion} builds={row.builds} onOpen={() => { props.onOpenChampion(row.champion); }} />}</For></ul>
        <Show when={unplayed().length > 0}>
          <div class="mt-4 flex items-center gap-2 text-muted">
            <For each={unplayed()}>
              {(champion) => (
                <button type="button" class="rounded-full opacity-60 hover:opacity-100" title={champion} onClick={() => { props.onOpenChampion(champion); }}>
                  <GameIcon src={championIconUrl(champion)} label={champion} size={32} round />
                </button>
              )}
            </For>
            <span class="ml-2">{t("pas encore joués")}</span>
          </div>
        </Show>
      </Show>
    </section>
  );
}
