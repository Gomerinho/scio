import { For, Show, type JSX } from "solid-js";

import { POOL_ROLES } from "../explorer/champions-model";
import type { ChampionPoolConfig } from "../shared/config-types";
import { formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl, itemIconUrl } from "../shared/icons";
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
    <button type="button" class="inline-flex items-center gap-1 text-[12px] font-semibold text-base-content/70 hover:text-base-content" onClick={() => { props.onClick(); }}>
      {props.label}
      <Icon name="chevronRight" size={13} />
    </button>
  );
}

function BuildRow(props: { readonly champion: string; readonly builds: ChampionBuilds | null; readonly onOpen: () => void }): JSX.Element {
  const games = (): number => props.builds?.games ?? 0;
  return (
    <button type="button" class="-mx-2 flex w-[calc(100%+1rem)] items-center gap-3 rounded-lg px-2 py-1.5 text-left text-muted hover:bg-base-200" onClick={() => { props.onOpen(); }}>
      <GameIcon src={championIconUrl(props.champion)} label={props.champion} size={32} round />
      <span class="w-[76px] min-w-0 shrink-0">
        <span class="block truncate text-[12.5px] font-semibold text-base-content">{props.champion}</span>
        <span class="block text-[11.5px] tabular-nums">{games() > 0 ? `${String(games())} ${t("p.")}` : t("aucune partie")}</span>
      </span>
      <Show
        when={props.builds?.best}
        fallback={<span class="flex-1 text-[11.5px]">{games() > 0 ? t("Pas encore assez de parties") : ""}</span>}
      >
        {(best) => (
          <>
            <span class="flex flex-1 gap-[3px]">
              <For each={best().items}>{(id, index) => <GameIcon src={itemIconUrl(id)} label={best().names[index()] ?? String(id)} size={24} />}</For>
            </span>
            <b
              class="text-[13px] tabular-nums"
              classList={{ "text-base-content": best().wins * 2 >= best().games }}
              title={`${t("Victoires avec ce build")} : ${formatWinRatio(best().wins, best().games)}`}
            >
              {best().wins} V {t("sur")} {best().games}
            </b>
          </>
        )}
      </Show>
      <Icon name="chevronRight" size={14} />
    </button>
  );
}

function DetourTip(props: { readonly detour: WinningDetour }): JSX.Element {
  return (
    <div class="flex items-start gap-2.5 rounded-[10px] bg-base-200 px-3 py-2.5 text-[12.5px] text-base-content/70">
      <GameIcon src={itemIconUrl(props.detour.itemId)} label={props.detour.item} size={26} />
      <p>
        <b class="text-base-content">{t("Ton écart qui gagne")}</b> : {props.detour.item} {t("sur")} {props.detour.champion},{" "}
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
  return (
    <section class="flex min-w-0 flex-col gap-3.5">
      <Show when={judged()}>
        <div class="flex items-center gap-4 border-b border-line pb-2.5 text-[12.5px] whitespace-nowrap tabular-nums">
          <span class="text-muted">{t("Victoires")}</span>
          <span><span class="text-muted">{t("plan Scio suivi")}</span> <b>{formatWinRatio(props.plan.followedWins, props.plan.followedGames)}</b></span>
          <span><span class="text-muted">{t("ignoré")}</span> <b class="text-muted">{formatWinRatio(props.plan.ignoredWins, props.plan.ignoredGames)}</b></span>
          <span class="flex-1" />
          <LinkButton label={t("Progression")} onClick={props.onOpenProgress} />
        </div>
      </Show>
      <div>
        <div class="mb-1.5 flex items-center gap-2.5">
          <h3 class="scio-label">{t("Tes builds qui gagnent")}</h3>
          <span class="flex-1" />
          <LinkButton label={t("Champions")} onClick={props.onOpenChampions} />
        </div>
        <Show
          when={shownChampions(props.pool, props.review).length > 0}
          fallback={<p class="text-[12.5px] text-muted">{t("Ajoute des champions à ton pool pour suivre leurs builds.")}</p>}
        >
          <For each={shownChampions(props.pool, props.review)}>
            {(champion) => <BuildRow champion={champion} builds={findBuilds(props.review, champion)} onOpen={() => { props.onOpenChampion(champion); }} />}
          </For>
        </Show>
      </div>
      <Show when={props.review.detour}>{(detour) => <DetourTip detour={detour()} />}</Show>
    </section>
  );
}
