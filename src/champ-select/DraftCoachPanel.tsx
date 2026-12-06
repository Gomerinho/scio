import { For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPickRate, formatWinRate, isLowSample } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { BanSuggestion, DraftCoach, PoolPick, ResolvedCounter } from "../shared/types";
import { tileClass } from "./BenchPanel";

const TILE_GRID = "grid gap-2 sm:grid-cols-2 lg:grid-cols-3";

function WinRate(props: { readonly value: number; readonly tone?: "warning" }): JSX.Element {
  return (
    <span
      class="text-sm font-bold tabular-nums"
      classList={{ "text-success": props.tone === undefined && props.value >= 0.5, "text-warning": props.tone === "warning" || props.value < 0.5 }}
    >
      {formatWinRate(props.value)}
    </span>
  );
}

function PoolRow(props: { readonly pick: PoolPick }): JSX.Element {
  const winRate = (): number | null => props.pick.matchupWinRate ?? props.pick.baselineWinRate;
  return (
    <div class={`flex items-start gap-3 ${tileClass(true)}`}>
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={38} round />
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="flex items-baseline gap-1.5">
          <span class="truncate text-sm font-semibold">{props.pick.championName}</span>
          <span class="scio-label">{props.pick.isCurrent ? t("Actuel") : t("Ton pool")}</span>
        </div>
        <For each={props.pick.reasons}>{(reason) => <p class="text-[11px] text-base-content/70">{reason}</p>}</For>
      </div>
      <Show when={winRate()}>{(wr) => <WinRate value={wr()} />}</Show>
    </div>
  );
}

function CounterRow(props: { readonly counter: ResolvedCounter }): JSX.Element {
  return (
    <div class={`flex items-center gap-3 ${tileClass(false)}`}>
      <GameIcon src={championIconUrl(props.counter.championName)} label={props.counter.championName} size={38} round />
      <div class="min-w-0 flex-1">
        <div class="flex items-center gap-1.5">
          <span class="truncate text-sm font-semibold">{props.counter.championName}</span>
          <Show when={isLowSample(props.counter.games)}>
            <span class="shrink-0 rounded-full bg-warning/15 px-1.5 text-[11px] font-semibold text-warning">{t("Échantillon faible")}</span>
          </Show>
        </div>
        <p class="text-[11px] text-muted tabular-nums">
          {formatGamesCount(props.counter.games)}
          <Show when={props.counter.pickRate > 0}>{` · ${formatPickRate(props.counter.pickRate)} ${t("pick")}`}</Show>
        </p>
      </div>
      <WinRate value={props.counter.winRate} />
    </div>
  );
}

function BanRow(props: { readonly ban: BanSuggestion }): JSX.Element {
  return (
    <div class={`flex items-center gap-3 ${tileClass(false)}`}>
      <GameIcon src={championIconUrl(props.ban.championName)} label={props.ban.championName} size={38} round />
      <div class="min-w-0 flex-1">
        <span class="truncate text-sm font-semibold">{props.ban.championName}</span>
        <p class="truncate text-[11px] text-muted">{t("Menace :")} {props.ban.threatened.join(" · ")}</p>
      </div>
      <span title={t("Pire win rate de ton pool contre ce champion")}>
        <WinRate value={props.ban.worstWinRate} tone="warning" />
      </span>
    </div>
  );
}

function NeedsAndBans(props: { readonly coach: DraftCoach }): JSX.Element {
  return (
    <section class="scio-panel space-y-3 p-4">
      <div class="flex flex-wrap items-center gap-2">
        <span class="scio-label mr-1">{t("Besoins de ton équipe")}</span>
        <For each={props.coach.missing} fallback={<span class="text-xs text-muted">{t("Aucun manque détecté pour l'instant.")}</span>}>
          {(need) => <span class="rounded-full border border-frame bg-base-200 px-2.5 py-0.5 text-xs font-semibold">{need}</span>}
        </For>
      </div>
      <Show when={props.coach.bans.length > 0}>
        <div class="space-y-2 border-t border-line pt-3">
          <span class="scio-label">{t("Bans suggérés")}</span>
          <div class={TILE_GRID}>
            <For each={props.coach.bans}>{(ban) => <BanRow ban={ban} />}</For>
          </div>
        </div>
      </Show>
    </section>
  );
}

function PicksHeader(props: { readonly opponentName: string | null }): JSX.Element {
  return (
    <Show
      when={props.opponentName}
      fallback={
        <div class="flex items-center gap-2">
          <span class="scio-label">{t("Meilleurs picks")}</span>
          <span class="text-[11px] text-muted">{t("Clique un ennemi dans la draft pour voir les counters dédiés.")}</span>
        </div>
      }
    >
      {(opponent) => (
        <div class="flex items-center gap-2">
          <span class="scio-label">{t("Meilleurs picks contre")}</span>
          <GameIcon src={championIconUrl(opponent())} label={opponent()} size={20} round />
          <span class="text-sm font-semibold text-error">{opponent()}</span>
        </div>
      )}
    </Show>
  );
}

function PoolSection(props: { readonly pool: readonly PoolPick[]; readonly onOpenPool: () => void }): JSX.Element {
  return (
    <Show
      when={props.pool.length > 0}
      fallback={
        <div class="flex flex-wrap items-center gap-3">
          <p class="text-sm text-base-content/70">{t("Aucun champion de ton pool n'est disponible pour ce rôle.")}</p>
          <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" onClick={() => { props.onOpenPool(); }}>
            {t("Configurer ton pool")}
          </button>
        </div>
      }
    >
      <div class={TILE_GRID}>
        <For each={props.pool}>{(pick) => <PoolRow pick={pick} />}</For>
      </div>
    </Show>
  );
}

export function DraftPanel(props: {
  readonly coach: DraftCoach | null;
  readonly opponentName: string | null;
  readonly counters: readonly ResolvedCounter[];
  readonly onOpenPool: () => void;
}): JSX.Element {
  const metaCounters = (): readonly ResolvedCounter[] => {
    const pooled = new Set(props.coach?.pool.map((pick) => pick.championName));
    return props.counters.filter((counter) => !pooled.has(counter.championName));
  };
  return (
    <div class="space-y-3.5">
      <Show when={props.coach}>{(coach) => <NeedsAndBans coach={coach()} />}</Show>
      <section class="scio-panel space-y-3 p-4">
        <PicksHeader opponentName={props.opponentName} />
        <PoolSection pool={props.coach?.pool ?? []} onOpenPool={props.onOpenPool} />
        <div class="space-y-2 border-t border-line pt-3">
          <span class="scio-label">{t("Counters méta")}</span>
          <Show
            when={metaCounters().length > 0}
            fallback={<p class="text-sm text-base-content/70">{t("Aucun counter disponible pour ce mode ou ce rôle.")}</p>}
          >
            <div class={TILE_GRID}>
              <For each={metaCounters()}>{(counter) => <CounterRow counter={counter} />}</For>
            </div>
          </Show>
        </div>
      </section>
    </div>
  );
}
