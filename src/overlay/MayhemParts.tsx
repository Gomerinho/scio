import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { augmentIconUrl } from "../shared/icons";
import type {
  AiProvider,
  AramModifiersSnapshot,
  AugmentAdvice,
  AugmentEntry,
  AugmentScoreAdvice,
  MayhemAugmentEvaluation,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
} from "../shared/types";

const RARITY_LABELS: Readonly<Record<AugmentEntry["rarity"], string>> = {
  prismatic: "Prismatique",
  gold: "Or",
  silver: "Argent",
};

export function rarityLabel(rarity: AugmentEntry["rarity"]): string {
  return RARITY_LABELS[rarity];
}

function rarityRing(tier: string): string {
  const norm = tier.toLowerCase();
  if (norm.startsWith("pris")) {
    return "ring-2 ring-fuchsia-300/80";
  }
  if (norm.startsWith("or") || norm.startsWith("gold")) {
    return "ring-2 ring-gold/80";
  }
  return "ring-2 ring-slate-300/60";
}

export function AugmentIcon(props: {
  readonly augment: Pick<MayhemAugmentSnapshot, "id" | "name" | "tier">;
  readonly size: number;
}): JSX.Element {
  return (
    <GameIcon
      src={augmentIconUrl(props.augment.id, props.augment.name)}
      label={props.augment.name}
      size={props.size}
      round
      class={`bg-base-200 ${rarityRing(props.augment.tier)}`}
      title={`${props.augment.name} (${props.augment.tier})`}
    />
  );
}

export function MayhemStatusBanner(props: {
  readonly picked: readonly MayhemAugmentSnapshot[];
  readonly rerolls: number;
  readonly advice: MayhemPickAdvice | null;
  readonly aiAdvice: AugmentAdvice | null;
  readonly aiFallback: string | null;
  readonly aiExhausted: boolean;
  readonly aiProvider: AiProvider;
  readonly aiLoading: boolean;
  readonly mods: AramModifiersSnapshot | null;
  readonly onRequestAi: () => void;
  readonly onReroll: () => void;
}): JSX.Element {
  const reroll = (): boolean => props.advice?.shouldReroll === true;

  return (
    <div class="flex items-center gap-2">
      <div class="flex items-center gap-1" title="Augments acquises">
        <For each={props.picked} fallback={<span class="text-[11px] text-muted">Aucune augment</span>}>
          {(aug) => <AugmentIcon augment={aug} size={22} />}
        </For>
      </div>
      <Show when={props.advice}>
        {(adv) => (
          <span
            class="max-w-[17rem] truncate text-[11px] font-semibold"
            classList={{ "text-warning": reroll() || adv().rerollIndices.length > 0, "text-success": !reroll() && adv().rerollIndices.length === 0 }}
            title={adv().rerollReason}
          >
            {adv().rerollReason}
          </span>
        )}
      </Show>
      <div class="ml-auto flex items-center gap-2">
        <Show when={props.mods}>{(mods) => <AramModifiersBar mods={mods()} />}</Show>
        <Show when={props.aiProvider !== "off"}>
          <button
            type="button"
            class="rounded-sm border border-secondary/40 px-1.5 text-[10px] font-semibold leading-5 text-secondary hover:bg-secondary/15 disabled:opacity-40"
            disabled={props.aiLoading || props.aiExhausted}
            title={props.aiAdvice?.microReason ?? props.aiFallback ?? "Demander un avis IA"}
            onClick={() => { props.onRequestAi(); }}
          >
            {props.aiLoading ? "IA…" : "IA"}
          </button>
        </Show>
        <button
          type="button"
          class="inline-flex items-center gap-[3px] rounded-sm border px-1.5 text-[10px] font-bold leading-5 tabular-nums disabled:opacity-40"
          classList={{
            "border-warning/70 bg-warning/15 text-warning": reroll(),
            "border-line text-base-content/80 hover:border-accent": !reroll(),
          }}
          aria-label={`Relance ${String(props.rerolls)}`}
          title={`Relance ${String(props.rerolls)}`}
          disabled={props.rerolls === 0}
          onClick={() => { props.onReroll(); }}
        >
          <Icon name="reroll" size={10} />
          {props.rerolls}
        </button>
      </div>
    </div>
  );
}

function ModifierChip(props: { readonly label: string; readonly value: number; readonly lowerIsBetter?: boolean }): JSX.Element {
  const delta = (): number => Math.round((props.value - 1) * 100);
  const good = (): boolean => (props.lowerIsBetter === true ? delta() < 0 : delta() > 0);
  return (
    <Show when={delta() !== 0}>
      <span class="tabular-nums">
        <span class="text-muted">{props.label}</span>{" "}
        <span classList={{ "text-success": good(), "text-error": !good() }}>
          {formatModifierPercent(props.value)}
        </span>
      </span>
    </Show>
  );
}

export function AramModifiersBar(props: { readonly mods: AramModifiersSnapshot }): JSX.Element {
  return (
    <div class="flex flex-wrap gap-x-2.5 gap-y-0.5 text-[10px] font-semibold" title="Équilibrage ARAM du champion">
      <ModifierChip label="DGT" value={props.mods.dmgDealt} />
      <ModifierChip label="SUBIS" value={props.mods.dmgTaken} lowerIsBetter />
      <ModifierChip label="SOINS" value={props.mods.healing} />
      <ModifierChip label="BOUCL." value={props.mods.shielding} />
      <Show when={props.mods.abilityHaste !== 0}>
        <span class="tabular-nums">
          <span class="text-muted">HÂTE</span> <span class="text-info">{props.mods.abilityHaste}</span>
        </span>
      </Show>
    </div>
  );
}

export function scoreClass(score: number): string {
  if (score >= 8) {
    return "bg-success/20 text-success";
  }
  return score >= 7 ? "bg-info/15 text-info" : "bg-base-300 text-base-content/70";
}

export function OfferedAugmentCard(props: {
  readonly augment: MayhemAugmentSnapshot;
  readonly evaluation: MayhemAugmentEvaluation | undefined;
  readonly aiScore: AugmentScoreAdvice | undefined;
  readonly isAiPick: boolean;
  readonly activeSlot: boolean;
  readonly isBest: boolean;
  readonly rerollHint: boolean;
  readonly expanded: boolean;
  readonly onFocusSlot: () => void;
  readonly onPick: () => void;
}): JSX.Element {
  const reason = (): string => props.aiScore?.microReason ?? props.evaluation?.reason ?? props.augment.summary;

  return (
    <div
      class="relative flex flex-col gap-1 rounded-sm border p-1.5"
      title={reason()}
      classList={{
        "border-success/70 bg-success/10": props.isBest,
        "border-primary/60": !props.isBest && props.activeSlot,
        "border-line bg-base-200/60": !props.isBest && !props.activeSlot,
      }}
    >
      <Show when={props.isBest}>
        <span class="absolute -top-2 left-2 rounded-sm bg-success px-1 text-[9px] font-bold leading-4 text-success-content">MEILLEUR</span>
      </Show>
      <Show when={props.rerollHint}>
        <span class="absolute -top-2 right-2 inline-flex items-center gap-[3px] rounded-sm bg-warning px-1 text-[9px] font-bold leading-4 text-warning-content">
          <Icon name="reroll" size={9} />
          Relance
        </span>
      </Show>
      <button type="button" class="flex items-center gap-2 text-left" onClick={() => { props.onFocusSlot(); }}>
        <AugmentIcon augment={props.augment} size={28} />
        <div class="min-w-0 flex-1">
          <div class="truncate text-xs font-semibold leading-tight">{props.augment.name}</div>
          <div class="mt-0.5 flex items-center gap-1">
            <Show when={props.evaluation}>
              {(ev) => (
                <span class={`rounded-sm px-1 text-[10px] font-bold leading-4 tabular-nums ${scoreClass(ev().score)}`}>
                  {ev().tier} {ev().score.toFixed(1)}
                </span>
              )}
            </Show>
            <Show when={props.evaluation?.rank}>
              {(rank) => <span class="text-[10px] font-semibold text-muted tabular-nums" title="Rang dans sa rareté pour ton champion">n°{rank()}</span>}
            </Show>
            <Show when={props.aiScore}>
              {(ai) => (
                <span
                  class="rounded-sm px-1 text-[10px] font-bold leading-4 tabular-nums"
                  classList={{ "bg-secondary text-secondary-content": props.isAiPick, "text-secondary ring-1 ring-secondary/50": !props.isAiPick }}
                >
                  IA {ai().score.toFixed(1)}
                </span>
              )}
            </Show>
          </div>
        </div>
      </button>
      <Show when={props.expanded}>
        <p class="line-clamp-2 text-[10px] leading-snug text-base-content/65">{reason()}</p>
        <button
          type="button"
          class="self-end rounded-sm px-1.5 text-[10px] font-semibold leading-5 text-base-content/70 hover:bg-base-content/10 hover:text-base-content"
          onClick={() => { props.onPick(); }}
        >
          Choisir
        </button>
      </Show>
    </div>
  );
}

export function AugmentSearchBox(props: {
  readonly activeSlot: number;
  readonly query: string;
  readonly results: readonly AugmentEntry[];
  readonly onQueryChange: (value: string) => void;
  readonly onSelectSlot: (slot: number) => void;
  readonly onPickResult: (entry: AugmentEntry) => void;
}): JSX.Element {
  return (
    <div class="space-y-1.5">
      <div class="flex items-center gap-1">
        <For each={[0, 1, 2]}>
          {(idx) => (
            <button
              type="button"
              class="h-6 w-6 rounded-sm text-[10px] font-bold"
              classList={{
                "bg-primary text-primary-content": props.activeSlot === idx,
                "text-base-content/70 ring-1 ring-line hover:ring-accent": props.activeSlot !== idx,
              }}
              title={`Remplacer l'offre n°${String(idx + 1)}`}
              onClick={() => { props.onSelectSlot(idx); }}
            >
              {idx + 1}
            </button>
          )}
        </For>
        <input
          type="text"
          value={props.query}
          placeholder="Corriger une offre…"
          class="input input-xs h-6 min-w-0 flex-1 border-line bg-base-200"
          onInput={(event) => { props.onQueryChange(event.currentTarget.value); }}
          onKeyDown={(event) => {
            const first = props.results[0];
            if (event.key === "Enter" && first !== undefined) {
              event.preventDefault();
              props.onPickResult(first);
            }
          }}
        />
      </div>
      <Show when={props.query.trim().length > 0 && props.results.length > 0}>
        <div class="flex flex-wrap gap-1">
          <For each={props.results.slice(0, 6)}>
            {(entry) => (
              <button
                type="button"
                class="flex items-center gap-1 rounded-sm py-0.5 pr-1.5 pl-0.5 text-[11px] ring-1 ring-line hover:ring-accent"
                onClick={() => { props.onPickResult(entry); }}
              >
                <AugmentIcon augment={{ id: entry.apiName, name: entry.name, tier: rarityLabel(entry.rarity) }} size={18} />
                {entry.name}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
