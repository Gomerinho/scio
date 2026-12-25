import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { augmentIconUrl } from "../shared/icons";
import type {
  AiProvider, AramModifiersSnapshot, AugmentAdvice, AugmentEntry, AugmentScoreAdvice,
  MayhemAugmentEvaluation, MayhemAugmentSnapshot, MayhemPickAdvice,
} from "../shared/types";

const RARITY_LABELS: Readonly<Record<AugmentEntry["rarity"], string>> = {
  prismatic: "Prismatique", gold: "Or", silver: "Argent",
};

export function rarityLabel(rarity: AugmentEntry["rarity"]): string {
  return RARITY_LABELS[rarity];
}

export const formatScore = (score: number): string => score.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

function rarityRing(tier: string): string {
  const norm = tier.toLowerCase();
  if (norm.startsWith("pris")) { return "ring-2 ring-prismatic"; }
  return norm.startsWith("or") || norm.startsWith("gold") ? "ring-2 ring-gold/80" : "ring-2 ring-silver";
}

export function AugmentIcon(props: { readonly augment: Pick<MayhemAugmentSnapshot, "id" | "name" | "tier">; readonly size: number }): JSX.Element {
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

export function AramModifiersBar(props: { readonly mods: AramModifiersSnapshot }): JSX.Element {
  const items = (): readonly (readonly [string, number, boolean])[] => [
    ["Dégâts", props.mods.dmgDealt, false],
    ["Subis", props.mods.dmgTaken, true],
    ["Soins", props.mods.healing, false],
    ["Boucliers", props.mods.shielding, false],
  ];
  return (
    <div class="flex flex-wrap gap-x-3 gap-y-1 text-[12px] font-semibold" title="Équilibrage ARAM du champion">
      <For each={items()}>
        {([label, value, lowerIsBetter]) => {
          const delta = Math.round((value - 1) * 100);
          const good = lowerIsBetter ? delta < 0 : delta > 0;
          return (
            <Show when={delta !== 0}>
              <span class="tabular-nums">
                <span class="text-muted">{label}</span>{" "}
                <span classList={{ "text-success": good, "text-error": !good }}>{formatModifierPercent(value)}</span>
              </span>
            </Show>
          );
        }}
      </For>
      <Show when={props.mods.abilityHaste !== 0}>
        <span class="tabular-nums">
          <span class="text-muted">Hâte</span>{" "}
          <span classList={{ "text-success": props.mods.abilityHaste > 0, "text-error": props.mods.abilityHaste < 0 }}>{props.mods.abilityHaste > 0 ? "+" : ""}{props.mods.abilityHaste}</span>
        </span>
      </Show>
    </div>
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
  readonly onRequestAi: () => void;
  readonly onReroll: () => void;
}): JSX.Element {
  const reroll = (): boolean => props.advice?.shouldReroll === true;
  return (
    <div class="flex items-center gap-2">
      <div class="flex shrink-0 items-center gap-1" title="Augments acquises">
        <For each={props.picked} fallback={<span class="text-[12px] text-muted">Aucune augment</span>}>
          {(aug) => <AugmentIcon augment={aug} size={22} />}
        </For>
      </div>
      <Show when={props.advice}>
        {(adv) => (
          <span
            class="min-w-0 flex-1 truncate text-[12px] font-semibold"
            classList={{ "text-warning": reroll() || adv().rerollIndices.length > 0, "text-success": !reroll() && adv().rerollIndices.length === 0 }}
            title={adv().rerollReason}
          >
            {adv().rerollReason}
          </span>
        )}
      </Show>
      <div class="ml-auto flex shrink-0 items-center gap-2">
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
        <Show
          when={import.meta.env.DEV}
          fallback={<span class="inline-flex items-center gap-1 text-[10px] font-semibold tabular-nums" classList={{ "text-warning": reroll() }} title={`Relances restantes : ${String(props.rerolls)}`}><Icon name="reroll" size={10} />{props.rerolls}</span>}
        >
          <button
            type="button"
            class="inline-flex items-center gap-1 rounded-sm border px-1.5 text-[10px] font-semibold leading-5 tabular-nums disabled:opacity-40"
            classList={{ "border-warning/70 bg-warning/15 text-warning": reroll(), "border-line text-base-content/80 hover:border-accent": !reroll() }}
            aria-label={`Relance ${String(props.rerolls)}`}
            title={`Relance ${String(props.rerolls)}`}
            disabled={props.rerolls === 0}
            onClick={() => { props.onReroll(); }}
          >
            <Icon name="reroll" size={10} />
            {props.rerolls}
          </button>
        </Show>
      </div>
    </div>
  );
}

export function scoreClass(score: number): string {
  if (score >= 8) { return "text-success"; }
  return score >= 7 ? "text-base-content" : "text-muted";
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
      class="flex flex-col gap-2 rounded-[2px] border p-2 transition-colors duration-200"
      title={reason()}
      classList={{
        "border-success/70 bg-success/10": props.isBest,
        "border-primary/60": !props.isBest && props.activeSlot,
        "border-line bg-base-content/[0.03]": !props.isBest && !props.activeSlot,
      }}
    >
      <button type="button" class="flex items-center gap-2 text-left" onClick={() => { props.onFocusSlot(); }}>
        <AugmentIcon augment={props.augment} size={28} />
        <div class="min-w-0 flex-1 space-y-1">
          <div class="truncate text-[12px] font-semibold leading-none">{props.augment.name}</div>
          <div class="flex items-baseline gap-2 text-[10px] leading-none font-semibold whitespace-nowrap tabular-nums">
            <Show when={props.evaluation}>{(ev) => <span class={scoreClass(ev().score)}>{ev().tier} {formatScore(ev().score)}</span>}</Show>
            <Show
              when={props.isBest}
              fallback={
                <Show
                  when={props.rerollHint}
                  fallback={<Show when={props.evaluation?.rank}>{(rank) => <span class="text-muted" title="Rang dans sa rareté pour ton champion">n°{rank()}</span>}</Show>}
                >
                  <span class="text-warning">Relance</span>
                </Show>
              }
            >
              <span class="text-success">Meilleur</span>
            </Show>
          </div>
          <Show when={props.aiScore}>
            {(ai) => <div class="text-[10px] leading-none font-semibold text-secondary tabular-nums">{props.isAiPick ? "Choix IA" : "IA"} {formatScore(ai().score)}</div>}
          </Show>
        </div>
      </button>
      <Show when={props.expanded}>
        <p class="line-clamp-2 text-[10px] leading-snug text-muted">{reason()}</p>
        <button type="button" class="self-end rounded-sm px-1.5 text-[10px] font-semibold leading-5 text-base-content/70 hover:bg-base-content/10 hover:text-base-content" onClick={() => { props.onPick(); }}>
          Je l'ai pris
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
    <div class="space-y-2">
      <div class="flex items-center gap-1">
        <For each={[0, 1, 2]}>
          {(idx) => (
            <button
              type="button"
              class="h-6 w-6 rounded-sm text-[10px] font-semibold"
              classList={{ "bg-primary text-primary-content": props.activeSlot === idx, "text-base-content/70 ring-1 ring-line hover:ring-accent": props.activeSlot !== idx }}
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
            if (event.key === "Enter" && first !== undefined) { event.preventDefault(); props.onPickResult(first); }
          }}
        />
      </div>
      <Show when={props.query.trim().length > 0 && props.results.length > 0}>
        <div class="flex flex-wrap gap-1">
          <For each={props.results.slice(0, 6)}>
            {(entry) => (
              <button type="button" class="flex items-center gap-1 rounded-sm py-0.5 pr-1.5 pl-0.5 text-[10px] ring-1 ring-line hover:ring-accent" onClick={() => { props.onPickResult(entry); }}>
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
