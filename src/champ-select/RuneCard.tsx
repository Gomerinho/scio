import { createEffect, createMemo, createSignal, For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPickRate, formatWinRate, isLowSample } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { runeIconUrl, runeName } from "../shared/runes";
import type { AdaptedRunePage, ChampSelectState, RunePageRecommendation } from "../shared/types";

function samePerks(a: readonly number[], b: readonly number[]): boolean {
  return a.length === b.length && a.every((id, idx) => id === b[idx]);
}

function RuneIcon(props: { readonly id: number; readonly size: number; readonly class?: string }): JSX.Element {
  return (
    <GameIcon
      src={runeIconUrl(props.id)}
      label={runeName(props.id)}
      size={props.size}
      round
      title={runeName(props.id)}
      class={`bg-base-300/70 ${props.class ?? ""}`}
    />
  );
}

function RuneTrees(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const keystone = (): number | undefined => props.page.selectedPerkIds[0];
  const primaryMinor = (): readonly number[] => props.page.selectedPerkIds.slice(1, 4);
  const secondary = (): readonly number[] => props.page.selectedPerkIds.slice(4, 6);

  return (
    <div class="grid grid-cols-[1fr_auto] gap-x-5 gap-y-3">
      <div class="space-y-2">
        <div class="flex items-center gap-1.5">
          <RuneIcon id={props.page.primaryStyleId} size={18} class="bg-transparent!" />
          <span class="text-xs font-semibold">{runeName(props.page.primaryStyleId)}</span>
        </div>
        <Show when={keystone()}>
          {(id) => (
            <div class="flex items-center gap-2.5">
              <RuneIcon id={id()} size={46} class="ring-1 ring-accent/60" />
              <span class="text-sm font-semibold">{runeName(id())}</span>
            </div>
          )}
        </Show>
        <div class="flex gap-2 pl-1">
          <For each={primaryMinor()}>{(id) => <RuneIcon id={id} size={30} />}</For>
        </div>
      </div>
      <div class="space-y-2">
        <div class="flex items-center gap-1.5">
          <RuneIcon id={props.page.subStyleId} size={18} class="bg-transparent!" />
          <span class="text-xs font-semibold">{runeName(props.page.subStyleId)}</span>
        </div>
        <div class="flex gap-2">
          <For each={secondary()}>{(id) => <RuneIcon id={id} size={30} />}</For>
        </div>
        <Show when={props.page.statShardIds.length > 0}>
          <div class="flex gap-1.5 pt-1">
            <For each={props.page.statShardIds}>{(id) => <RuneIcon id={id} size={20} />}</For>
          </div>
        </Show>
      </div>
    </div>
  );
}

function RuneMetricsBar(props: { readonly page: RunePageRecommendation }): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px] tabular-nums">
      <span
        class="font-semibold"
        classList={{ "text-success": props.page.winRate >= 0.5, "text-warning": props.page.winRate < 0.5 }}
      >
        {formatWinRate(props.page.winRate)} WR
      </span>
      <Show when={props.page.pickRate > 0}>
        <span class="text-muted">• {formatPickRate(props.page.pickRate)} pick</span>
      </Show>
      <span class="text-muted">
        • {props.page.games > 0 ? formatGamesCount(props.page.games) : "Preset local"}
      </span>
      <Show when={isLowSample(props.page.games)}>
        <span class="rounded-sm bg-warning/15 px-1.5 text-[10px] font-semibold text-warning">
          Échantillon faible
        </span>
      </Show>
    </div>
  );
}

function RuneVariantTabs(props: {
  readonly pages: readonly AdaptedRunePage[];
  readonly selectedIdx: number;
  readonly onSelect: (idx: number) => void;
}): JSX.Element {
  return (
    <Show when={props.pages.length > 1}>
      <div class="flex flex-wrap gap-1.5">
        <For each={props.pages}>
          {(adapted, idx) => (
            <button
              type="button"
              class="flex items-center gap-1.5 rounded-sm px-2 py-1 text-[11px] font-semibold transition-colors"
              classList={{
                "bg-accent/20 text-accent ring-1 ring-accent/60": props.selectedIdx === idx(),
                "bg-base-100 text-base-content/70 ring-1 ring-line hover:text-base-content": props.selectedIdx !== idx(),
              }}
              onClick={() => { props.onSelect(idx()); }}
            >
              <Show when={adapted.page.selectedPerkIds[0]}>
                {(keystone) => <RuneIcon id={keystone()} size={16} />}
              </Show>
              <span>{idx() === 0 ? "Recommandée" : `Alt #${String(idx() + 1)}`}</span>
              <span class="text-[10px] opacity-80 tabular-nums">{formatWinRate(adapted.page.winRate)}</span>
            </button>
          )}
        </For>
      </div>
    </Show>
  );
}

export function RuneCard(props: {
  readonly state: ChampSelectState;
  readonly resolvedRole: string;
  readonly runePages: readonly AdaptedRunePage[];
  readonly onImportRunes: (page: RunePageRecommendation | null) => void;
}): JSX.Element {
  const [selectedIdx, setSelectedIdx] = createSignal(0);
  const resetKey = createMemo(
    () => `${String(props.state.localChampionId)}:${props.resolvedRole}:${props.runePages[0]?.page.name ?? ""}`,
  );

  createEffect(() => {
    resetKey();
    setSelectedIdx(0);
  });

  const activeAdapted = (): AdaptedRunePage | null =>
    props.runePages[selectedIdx()] ?? props.runePages[0] ?? null;
  const activePage = (): RunePageRecommendation | null => activeAdapted()?.page ?? null;

  const isImported = (): boolean => {
    const page = activePage();
    const imported = props.state.importedRunes;
    return (
      props.state.runesImported &&
      page !== null &&
      imported !== null &&
      samePerks(imported.perkIds, [...page.selectedPerkIds, ...page.statShardIds])
    );
  };

  return (
    <div class="scio-panel flex flex-col gap-3 p-4">
      <div class="flex items-center justify-between gap-2">
        <span class="scio-label">Runes</span>
        <Show when={activePage()?.matchupSpecific === true}>
          <span class="rounded-sm bg-accent/15 px-1.5 text-[11px] font-semibold text-accent">
            Spécifique au matchup
          </span>
        </Show>
      </div>
      <RuneVariantTabs
        pages={props.runePages}
        selectedIdx={selectedIdx()}
        onSelect={(idx) => { setSelectedIdx(idx); }}
      />
      <Show when={activePage()} fallback={<p class="text-sm text-base-content/60">{props.state.runePageName}</p>}>
        {(page) => (
          <>
            <RuneMetricsBar page={page()} />
            <RuneTrees page={page()} />
            <For each={activeAdapted()?.adaptations ?? []}>
              {(note) => (
                <p class="rounded-sm bg-accent/15 px-2 py-1 text-[11px] font-semibold text-accent">{note}</p>
              )}
            </For>
          </>
        )}
      </Show>
      <div class="mt-auto space-y-1.5 pt-1">
        <button
          type="button"
          class="btn btn-sm w-full"
          classList={{ "btn-success btn-outline": isImported(), "btn-primary": !isImported() }}
          disabled={props.state.localChampionId === 0 || activePage() === null}
          onClick={() => { props.onImportRunes(activePage()); }}
        >
          {isImported() ? "✓ Runes importées" : "Importer dans le client"}
        </button>
        <p class="text-center text-[10px] text-muted">Import uniquement sur ton clic, conforme aux règles Riot.</p>
      </div>
    </div>
  );
}
