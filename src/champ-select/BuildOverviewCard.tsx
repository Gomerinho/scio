import { createMemo, For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPickRate, formatWinRate, isLowSample } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl, summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type {
  BuildInsight,
  BuildVariant,
  ChampSelectBundle,
  ChampSelectState,
  ResolvedBuildVariant,
  ResolvedItemRef,
  SkillKey,
} from "../shared/types";

const SKILL_ROWS: readonly SkillKey[] = ["Q", "W", "E", "R"];

function ItemStep(props: { readonly label: string; readonly items: readonly ResolvedItemRef[]; readonly alternatives?: boolean }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <span class="scio-label">{props.label}</span>
      <div class="flex items-start gap-1.5">
        <For each={props.items}>
          {(item, idx) => (
            <>
              <Show when={props.alternatives === true && idx() > 0}>
                <span class="mt-3 text-[10px] text-muted">ou</span>
              </Show>
              <div class="flex w-12 flex-col items-center gap-1" title={item.name}>
                <GameIcon src={itemIconUrl(item.id)} label={item.name} size={40} class="ring-1 ring-frame" />
                <Show when={item.totalGold > 0}>
                  <span class="text-[11px] font-semibold text-gold tabular-nums">{item.totalGold.toLocaleString("fr-FR")}</span>
                </Show>
              </div>
            </>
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
      <div class="flex flex-wrap items-baseline gap-x-2 gap-y-1 text-xs">
        <span class="font-semibold text-accent">{props.insight.style}</span>
        <Show when={props.insight.signatureItems.length > 0}>
          <span class="text-muted">se distingue par {props.insight.signatureItems.join(", ")}</span>
        </Show>
      </div>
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

function BuildVariantHeader(props: {
  readonly variants: readonly ResolvedBuildVariant[];
  readonly activeVariant: ResolvedBuildVariant | null;
  readonly selectedIdx: number;
  readonly importing: boolean;
  readonly disabled: boolean;
  readonly imported: boolean;
  readonly onSelect: (idx: number) => void;
  readonly onImport: () => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center justify-between gap-3 border-b border-line pb-3">
      <div class="space-y-1.5">
        <Show when={props.variants.length > 1}>
          <div class="flex flex-wrap gap-1.5">
            <For each={props.variants}>
              {(variant, idx) => (
                <button
                  type="button"
                  class="flex items-center gap-1.5 rounded-sm px-2.5 py-1 text-xs font-semibold transition-colors"
                  classList={{
                    "bg-accent/20 text-accent ring-1 ring-accent/60": props.selectedIdx === idx(),
                    "bg-base-100 text-base-content/70 ring-1 ring-line hover:text-base-content": props.selectedIdx !== idx(),
                  }}
                  onClick={() => { props.onSelect(idx()); }}
                >
                  <span>{variant.label}</span>
                  <span class="text-[11px] font-normal opacity-80">{variant.insight.style}</span>
                  <span class="text-[11px] opacity-80 tabular-nums">{formatWinRate(variant.winRate)}</span>
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show when={props.activeVariant}>
          {(variant) => (
            <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs tabular-nums">
              <span
                class="font-semibold"
                classList={{ "text-success": variant().winRate >= 0.5, "text-warning": variant().winRate < 0.5 }}
              >
                {formatWinRate(variant().winRate)} WR
              </span>
              <Show when={variant().pickRate > 0}>
                <span class="text-muted">• {formatPickRate(variant().pickRate)} pick</span>
              </Show>
              <span class="text-muted">
                • {variant().games > 0 ? formatGamesCount(variant().games) : "Preset local"}
              </span>
              <Show when={isLowSample(variant().games)}>
                <span class="rounded-sm bg-warning/15 px-1.5 text-[10px] font-semibold text-warning">
                  Échantillon faible
                </span>
              </Show>
            </div>
          )}
        </Show>
      </div>
      <div class="flex flex-col items-end gap-1">
        <button
          type="button"
          class="btn btn-sm"
          classList={{ "btn-success btn-outline": props.imported, "btn-primary": !props.imported }}
          disabled={props.disabled}
          onClick={() => { props.onImport(); }}
        >
          <Show when={!props.importing} fallback="Import en cours...">
            {props.imported ? "✓ Set importé" : "Importer le set d'items (1 clic)"}
          </Show>
        </button>
        <span class="text-[10px] text-muted">
          Boutique LoL • {props.variants.length > 1 ? "inclut les alternatives • " : ""}préserve tes sets perso
        </span>
      </div>
    </div>
  );
}

function pickItems(
  variantItems: readonly ResolvedItemRef[] | undefined,
  fallback: readonly ResolvedItemRef[],
): readonly ResolvedItemRef[] {
  return variantItems !== undefined && variantItems.length > 0 ? variantItems : fallback;
}

export function BuildOverviewCard(props: {
  readonly state: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly selectedIdx: number;
  readonly importedKey: string | null;
  readonly importingItemSet: boolean;
  readonly onSelectVariant: (idx: number) => void;
  readonly onImportItemSet: (variant: BuildVariant | null, variantKey: string) => Promise<boolean>;
}): JSX.Element {
  const contextKey = createMemo(
    () => `${String(props.state.localChampionId)}:${props.bundle.resolvedRole}:${String(props.bundle.opponentId ?? "")}`,
  );
  const effectiveIdx = (): number =>
    props.selectedIdx < props.bundle.buildVariants.length ? props.selectedIdx : 0;

  const activeVariant = (): ResolvedBuildVariant | null =>
    props.bundle.buildVariants[effectiveIdx()] ?? props.bundle.buildVariants[0] ?? null;
  const activeRawVariant = (): BuildVariant | null =>
    props.bundle.meta.buildVariants[effectiveIdx()] ?? props.bundle.meta.buildVariants[0] ?? null;
  const variantKey = createMemo(
    () => `${contextKey()}:${String(effectiveIdx())}:${activeVariant()?.label ?? "default"}`,
  );
  const isSetImported = (): boolean =>
    props.state.itemSetImported &&
    (props.importedKey === variantKey() || (props.importedKey === null && effectiveIdx() === 0));

  const starters = (): readonly ResolvedItemRef[] => pickItems(activeVariant()?.starterItems, props.bundle.starterItems);
  const boots = (): readonly ResolvedItemRef[] => pickItems(activeVariant()?.bootsItems, props.bundle.bootsItems);
  const core = (): readonly ResolvedItemRef[] => pickItems(activeVariant()?.coreItems, props.bundle.coreItems);
  const summoners = (): readonly [number, number] | null =>
    activeVariant()?.summonerSpells ?? props.bundle.meta.summonerSpells;

  return (
    <div class="scio-panel space-y-4 p-4">
      <BuildVariantHeader
        variants={props.bundle.buildVariants}
        activeVariant={activeVariant()}
        selectedIdx={effectiveIdx()}
        importing={props.importingItemSet}
        disabled={props.importingItemSet || props.state.localChampionId === 0}
        imported={isSetImported()}
        onSelect={(idx) => { props.onSelectVariant(idx); }}
        onImport={() => { void props.onImportItemSet(activeRawVariant(), variantKey()); }}
      />
      <Show when={activeVariant()}>
        {(variant) => (
          <BuildInsightPanel insight={variant().insight} hasAlternatives={props.bundle.buildVariants.length > 1} />
        )}
      </Show>
      <div class="flex flex-wrap items-start gap-x-8 gap-y-4">
        <Show when={starters().length > 0}>
          <ItemStep label="Départ" items={starters()} />
        </Show>
        <Show when={boots().length > 0}>
          <ItemStep label="Bottes" items={boots()} alternatives />
        </Show>
        <Show when={core().length > 0}>
          <ItemStep label="Build principal" items={core()} />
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
