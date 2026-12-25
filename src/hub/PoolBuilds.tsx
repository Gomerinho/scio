import { For, Show, type JSX } from "solid-js";

import { formatGamesCount } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { BuildReview, ChampionBuilds, WinningDetour } from "../shared/memory-types";

const MAX_CHAMPIONS = 8;
const MAX_ROWS = 3;

interface PoolRow { readonly champion: string; readonly builds: ChampionBuilds | null }

function poolRows(pool: readonly string[], review: BuildReview): readonly PoolRow[] {
  const names = pool.length > 0 ? pool : review.champions.map((row) => row.champion);
  const rows = [...new Set(names)].slice(0, MAX_CHAMPIONS).map((champion): PoolRow => {
    const builds = review.champions.find((row) => row.champion.toLowerCase() === champion.toLowerCase());
    return { champion, builds: builds !== undefined && builds.games > 0 ? builds : null };
  });
  return rows.toSorted((a, b) => (b.builds?.games ?? 0) - (a.builds?.games ?? 0));
}

function BuildRow(props: { readonly row: PoolRow; readonly onOpen: () => void }): JSX.Element {
  return (
    <li>
      <button
        type="button" class="-mx-2 grid w-[calc(100%+16px)] grid-cols-[40px_112px_minmax(0,1fr)_auto_16px] items-center gap-4 rounded-sm px-2 py-1 text-left hover:bg-panel"
        onClick={() => { props.onOpen(); }}
      >
        <GameIcon src={championIconUrl(props.row.champion)} label={props.row.champion} size={40} round />
        <span class="min-w-0">
          <span class="block truncate font-semibold">{props.row.champion}</span>
          <span class="block text-xs text-muted">{props.row.builds === null ? t("Pas encore joué") : formatGamesCount(props.row.builds.games)}</span>
        </span>
        <Show when={props.row.builds?.best} fallback={<span class="col-span-2 text-muted">{props.row.builds === null ? "" : t("Pas encore assez de parties")}</span>}>
          {(best) => (
            <>
              <span class="flex gap-1"><For each={best().items}>{(id, index) => <ItemIcon id={id} name={best().names[index()] ?? ""} size={32} radius={4} />}</For></span>
              <span>{best().wins} {best().wins > 1 ? t("victoires") : t("victoire")} {t("sur")} {best().games}</span>
            </>
          )}
        </Show>
        <Icon name="chevronRight" size={16} class="text-muted" />
      </button>
    </li>
  );
}

function detourText(detour: WinningDetour): string {
  return `${t("Hors plan,")} ${detour.item} ${t("sur")} ${detour.champion} ${t("te réussit :")} ${String(detour.wins)} ${t("victoires sur")} ${String(detour.games)}.`;
}

export function PoolBuilds(props: {
  readonly pool: readonly string[];
  readonly review: BuildReview;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const rows = (): readonly PoolRow[] => poolRows(props.pool, props.review);
  return (
    <section>
      <div class="flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <h2 class="text-lg font-semibold">{t("Tes builds")}</h2>
        <Show
          when={props.pool.length > 0}
          fallback={
            <span class="flex items-center gap-3 text-muted">
              {t("Ton pool est vide")}
              <button type="button" class="btn h-9 bg-base-300 text-base-content hover:brightness-125" onClick={() => { props.onOpenPool(); }}>{t("Configurer mon pool")}</button>
            </span>
          }
        >
          <span class="flex gap-2">
            <For each={rows().slice(MAX_ROWS)}>
              {(row) => (
                <button type="button" class="rounded-full hover:ring-2 hover:ring-frame" title={row.champion} onClick={() => { props.onOpenChampion(row.champion); }}>
                  <GameIcon src={championIconUrl(row.champion)} label={row.champion} title="" size={32} round />
                </button>
              )}
            </For>
          </span>
        </Show>
      </div>
      <Show when={props.review.detour}>{(detour) => <p class="text-muted">{detourText(detour())}</p>}</Show>
      <ul class="mt-2"><For each={rows().slice(0, MAX_ROWS)}>{(row) => <BuildRow row={row} onOpen={() => { props.onOpenChampion(row.champion); }} />}</For></ul>
    </section>
  );
}
