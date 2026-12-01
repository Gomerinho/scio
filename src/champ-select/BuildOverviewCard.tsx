import { createMemo, For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPickRate, formatWinRate, isLowSample } from "../shared/format";
import { activePage, BuildPageBoard } from "../shared/BuildPageBoard";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl, summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type {
  BuildInsight,
  BuildPage,
  ChampSelectBundle,
  ChampSelectState,
  ResolvedItemRef,
  SkillKey,
} from "../shared/types";

const SKILL_ROWS: readonly SkillKey[] = ["Q", "W", "E", "R"];

function StarterItems(props: { readonly items: readonly ResolvedItemRef[] }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <span class="scio-label">Départ</span>
      <div class="flex items-start gap-1.5">
        <For each={props.items}>
          {(item) => (
            <div class="flex w-12 flex-col items-center gap-1" title={item.name}>
              <GameIcon src={itemIconUrl(item.id)} label={item.name} size={40} class="ring-1 ring-frame" />
              <Show when={item.totalGold > 0}>
                <span class="text-[11px] font-semibold text-gold tabular-nums">{item.totalGold.toLocaleString("fr-FR")}</span>
              </Show>
            </div>
          )}
        </For>
      </div>
    </div>
  );
}

function SkillOrderGrid(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <div class="flex items-center gap-2">
        <span class="scio-label">Compétences</span>
        <div class="flex items-center gap-1 text-xs font-bold">
          <For each={props.priority}>
            {(key, idx) => (
              <>
                <Show when={idx() > 0}>
                  <span class="text-muted">›</span>
                </Show>
                <span classList={{ "text-accent": idx() === 0 }}>{key}</span>
              </>
            )}
          </For>
        </div>
      </div>
      <Show when={props.order.length > 0}>
        <div class="inline-grid gap-px" style={{ "grid-template-columns": `16px repeat(${String(props.order.length)}, 20px)` }}>
          <For each={SKILL_ROWS}>
            {(row) => (
              <>
                <span class="text-[10px] font-bold leading-5 text-base-content/70">{row}</span>
                <For each={props.order}>
                  {(key, idx) => (
                    <span
                      class="flex h-5 items-center justify-center text-[10px] font-bold tabular-nums"
                      classList={{
                        "bg-accent/25 text-accent": key === row && row !== "R",
                        "bg-primary/25 text-primary": key === row && row === "R",
                        "bg-base-300/60 text-transparent": key !== row,
                      }}
                    >
                      {idx() + 1}
                    </span>
                  )}
                </For>
              </>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

function InsightList(props: { readonly items: readonly string[]; readonly positive: boolean }): JSX.Element {
  return (
    <ul class="space-y-0.5">
      <For each={props.items}>
        {(item) => (
          <li class="flex gap-1.5 text-xs leading-snug">
            <span class="font-bold" classList={{ "text-success": props.positive, "text-error": !props.positive }}>
              {props.positive ? "+" : "−"}
            </span>
            <span class="text-base-content/85">{item}</span>
          </li>
        )}
      </For>
    </ul>
  );
}

function BuildInsightPanel(props: { readonly insight: BuildInsight; readonly hasAlternatives: boolean }): JSX.Element {
  return (
    <div class="space-y-2 rounded-sm bg-base-100/60 p-2.5 ring-1 ring-line">
      <Show when={props.insight.signatureItems.length > 0}>
        <p class="text-xs text-muted">Se distingue par {props.insight.signatureItems.join(", ")}</p>
      </Show>
      <Show
        when={props.insight.pros.length > 0 || props.insight.cons.length > 0}
        fallback={
          <Show when={props.hasAlternatives}>
            <span class="text-xs text-muted">Pas de différence marquée avec les autres builds.</span>
          </Show>
        }
      >
        <div class="grid gap-x-6 gap-y-1 sm:grid-cols-2">
          <InsightList items={props.insight.pros} positive />
          <InsightList items={props.insight.cons} positive={false} />
        </div>
      </Show>
    </div>
  );
}

function PageMetrics(props: { readonly page: BuildPage }): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs tabular-nums">
      <span class="font-semibold" classList={{ "text-success": props.page.winRate >= 0.5, "text-warning": props.page.winRate < 0.5 }}>
        {formatWinRate(props.page.winRate)} WR
      </span>
      <Show when={props.page.pickRate > 0}>
        <span class="text-muted">• {formatPickRate(props.page.pickRate)} pick</span>
      </Show>
      <span class="text-muted">• {props.page.games > 0 ? formatGamesCount(props.page.games) : "Preset local"}</span>
      <Show when={isLowSample(props.page.games)}>
        <span class="rounded-sm bg-warning/15 px-1.5 text-[10px] font-semibold text-warning">Échantillon faible</span>
      </Show>
    </div>
  );
}

function ImportButton(props: {
  readonly importing: boolean;
  readonly disabled: boolean;
  readonly imported: boolean;
  readonly pageCount: number;
  readonly onImport: () => void;
}): JSX.Element {
  const label = (): string => {
    if (props.pageCount < 2) {
      return props.imported ? "✓ Page importée" : "Importer la page d'items";
    }
    const count = String(props.pageCount);
    return props.imported ? `✓ ${count} pages importées` : `Importer les ${count} pages d'items`;
  };
  return (
    <div class="flex flex-col items-end gap-1">
      <button
        type="button"
        class="btn btn-sm"
        classList={{ "btn-success btn-outline": props.imported, "btn-primary": !props.imported }}
        disabled={props.disabled}
        onClick={() => { props.onImport(); }}
      >
        <Show when={!props.importing} fallback="Import en cours...">
          {label()}
        </Show>
      </button>
      <span class="text-[10px] text-muted">Boutique LoL • préserve tes sets perso</span>
    </div>
  );
}

export function BuildOverviewCard(props: {
  readonly state: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly choicePageId: string | null;
  readonly importedKey: string | null;
  readonly importingItemSet: boolean;
  readonly onSelectPage: (pageId: string) => void;
  readonly onImportItemSet: (pageId: string | null, importKey: string) => Promise<boolean>;
}): JSX.Element {
  const page = (): BuildPage | null => activePage(props.bundle.buildPages, props.choicePageId);
  const importKey = createMemo(
    () => `${String(props.state.localChampionId)}:${props.bundle.resolvedRole}:${String(props.bundle.opponentId ?? "")}`,
  );
  const isSetImported = (): boolean =>
    props.state.itemSetImported && (props.importedKey === null || props.importedKey === importKey());
  const starters = (): readonly ResolvedItemRef[] => page()?.starterItems ?? props.bundle.starterItems;
  const summoners = (): readonly [number, number] | null => page()?.summonerSpells ?? props.bundle.meta.summonerSpells;

  return (
    <div class="scio-panel space-y-4 p-4">
      <div class="flex flex-wrap items-start justify-between gap-3 border-b border-line pb-3">
        <div class="min-w-0 flex-1 space-y-2">
          <BuildPageBoard pages={props.bundle.buildPages} activeId={props.choicePageId} onSelectPage={props.onSelectPage} />
          <Show when={page()}>{(active) => <PageMetrics page={active()} />}</Show>
        </div>
        <ImportButton
          importing={props.importingItemSet}
          disabled={props.importingItemSet || props.state.localChampionId === 0}
          imported={isSetImported()}
          pageCount={props.bundle.buildPages.length}
          onImport={() => { void props.onImportItemSet(page()?.id ?? null, importKey()); }}
        />
      </div>
      <Show when={page()}>
        {(active) => <BuildInsightPanel insight={active().insight} hasAlternatives={props.bundle.buildPages.length > 1} />}
      </Show>
      <div class="flex flex-wrap items-start gap-x-8 gap-y-4">
        <Show when={starters().length > 0}>
          <StarterItems items={starters()} />
        </Show>
        <Show when={summoners()}>
          {(spells) => (
            <div class="space-y-1.5">
              <span class="scio-label">Sorts</span>
              <div class="flex gap-1.5">
                <For each={spells()}>
                  {(id) => <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={40} title={summonerSpellName(id)} class="ring-1 ring-frame" />}
                </For>
              </div>
            </div>
          )}
        </Show>
        <Show when={props.bundle.meta.skillPriority.length > 0}>
          <SkillOrderGrid priority={props.bundle.meta.skillPriority} order={props.bundle.meta.skillOrder.slice(0, 18)} />
        </Show>
      </div>
    </div>
  );
}
