import { For, Show, type JSX } from "solid-js";

import { POOL_ROLES } from "../explorer/champions-model";
import type { ChampionPoolConfig } from "../shared/types";
import { formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { BuildReview, ChampionBuilds, PlanStats, WinningDetour } from "../shared/memory-types";

const MAX_ROWS = 6;

function shownChampions(pool: ChampionPoolConfig, review: BuildReview): readonly string[] {
  const picked = POOL_ROLES.flatMap((role) => pool[role]);
  const names = picked.length > 0 ? picked : review.champions.map((row) => row.champion);
  return [...new Set(names)].slice(0, MAX_ROWS);
}

function findBuilds(review: BuildReview, champion: string): ChampionBuilds | null {
  return review.champions.find((row) => row.champion.toLowerCase() === champion.toLowerCase()) ?? null;
}

function LinkButton(props: { readonly label: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button type="button" class="inline-flex items-center gap-1 text-[12px] font-medium text-base-content/70 hover:text-base-content" onClick={() => { props.onClick(); }}>
      {props.label}
      <Icon name="chevronRight" size={12} />
    </button>
  );
}

function BuildRow(props: { readonly champion: string; readonly builds: ChampionBuilds; readonly onOpen: () => void }): JSX.Element {
  return (
    <button type="button" class="-mx-2 flex w-[calc(100%+1rem)] items-center gap-3 rounded-lg px-2 py-2 text-left text-muted hover:bg-base-200" onClick={() => { props.onOpen(); }}>
      <GameIcon src={championIconUrl(props.champion)} label={props.champion} size={32} round />
      <span class="w-20 min-w-0 shrink-0">
        <span class="block truncate text-[14px] text-base-content">{props.champion}</span>
        <span class="block text-[12px] tabular-nums">{props.builds.games} {t("p.")}</span>
      </span>
      <Show when={props.builds.best} fallback={<span class="flex-1 text-[12px]">{t("Pas encore assez de parties")}</span>}>
        {(best) => (
          <>
            <span class="flex flex-1 gap-1">
              <For each={best().items}>{(id, index) => <ItemIcon id={id} name={best().names[index()] ?? ""} size={24} />}</For>
            </span>
            <span
              class="text-[14px] tabular-nums"
              classList={{ "text-base-content": best().wins * 2 >= best().games }}
              title={`${t("Victoires avec ce build")} : ${formatWinRatio(best().wins, best().games)} WR`}
            >
              {best().wins} V {t("sur")} {best().games}
            </span>
          </>
        )}
      </Show>
      <Icon name="chevronRight" size={14} />
    </button>
  );
}

function UnplayedRow(props: { readonly champions: readonly string[]; readonly onOpen: (champion: string) => void }): JSX.Element {
  return (
    <div class="mt-2 flex items-center gap-3">
      <span class="flex -space-x-1">
        <For each={props.champions}>
          {(champion) => (
            <button type="button" class="rounded-full ring-2 ring-base-100 hover:z-10" title={champion} onClick={() => { props.onOpen(champion); }}>
              <GameIcon src={championIconUrl(champion)} label={champion} size={24} round />
            </button>
          )}
        </For>
      </span>
      <span class="text-[12px] text-muted">{t("pas encore joués")}</span>
    </div>
  );
}

function DetourTip(props: { readonly detour: WinningDetour }): JSX.Element {
  return (
    <div class="flex items-start gap-3 rounded-[10px] bg-base-200 p-3 text-[12px] text-base-content/70">
      <ItemIcon id={props.detour.itemId} name={props.detour.item} size={24} />
      <p>
        <span class="text-base-content">{t("Ton écart qui gagne")}</span> : {props.detour.item} {t("sur")} {props.detour.champion},{" "}
        <span class="tabular-nums">{props.detour.wins} V {t("sur")} {props.detour.games}</span>, {t("hors plan")}.
      </p>
    </div>
  );
}

export function PoolBuilds(props: {
  readonly pool: ChampionPoolConfig;
  readonly review: BuildReview;
  readonly plan: PlanStats;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenChampions: () => void;
  readonly onOpenProgress: () => void;
}): JSX.Element {
  const judged = (): boolean => props.plan.followedGames + props.plan.ignoredGames > 0;
  const champions = (): readonly string[] => shownChampions(props.pool, props.review);
  const played = (): readonly { readonly champion: string; readonly builds: ChampionBuilds }[] =>
    champions().flatMap((champion) => {
      const builds = findBuilds(props.review, champion);
      return builds !== null && builds.games > 0 ? [{ champion, builds }] : [];
    });
  const unplayed = (): readonly string[] => champions().filter((champion) => !played().some((row) => row.champion === champion));
  return (
    <section class="flex min-w-0 flex-col gap-4">
      <Show when={judged()}>
        <div class="flex items-center gap-4 border-b border-line pb-3 text-[12px] whitespace-nowrap tabular-nums">
          <span><span class="text-muted">{t("plan Scio suivi")}</span> <span class="text-base-content">{formatWinRatio(props.plan.followedWins, props.plan.followedGames)} WR</span></span>
          <Show when={props.plan.ignoredGames > 0}>
            <span class="text-muted">{t("ignoré")} {formatWinRatio(props.plan.ignoredWins, props.plan.ignoredGames)} WR</span>
          </Show>
          <span class="flex-1" />
          <LinkButton label={t("Progression")} onClick={props.onOpenProgress} />
        </div>
      </Show>
      <div>
        <div class="mb-2 flex items-center gap-3">
          <h3 class="scio-label">{t("Tes builds qui gagnent")}</h3>
          <span class="flex-1" />
          <LinkButton label={t("Champions")} onClick={props.onOpenChampions} />
        </div>
        <Show
          when={champions().length > 0}
          fallback={<p class="text-[12px] text-muted">{t("Ajoute des champions à ton pool pour suivre leurs builds.")}</p>}
        >
          <For each={played()}>
            {(row) => <BuildRow champion={row.champion} builds={row.builds} onOpen={() => { props.onOpenChampion(row.champion); }} />}
          </For>
          <Show when={unplayed().length > 0}><UnplayedRow champions={unplayed()} onOpen={props.onOpenChampion} /></Show>
        </Show>
      </div>
      <Show when={props.review.detour}>{(detour) => <DetourTip detour={detour()} />}</Show>
    </section>
  );
}
