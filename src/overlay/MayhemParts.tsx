import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import type {
  AramModifiersSnapshot,
  AugmentEntry,
  AugmentScoreAdvice,
  MayhemAugmentEvaluation,
  MayhemAugmentSnapshot,
} from "../shared/types";

const RARITY_LABELS: Readonly<Record<AugmentEntry["rarity"], string>> = {
  prismatic: "Prismatique",
  gold: "Or",
  silver: "Argent",
};

export function rarityLabel(rarity: AugmentEntry["rarity"]): string {
  return RARITY_LABELS[rarity];
}

export function AramModifiersBar(props: { readonly mods: AramModifiersSnapshot }): JSX.Element {
  return (
    <div class="flex flex-wrap gap-1.5 text-[11px] tabular-nums">
      <span class="badge badge-neutral badge-xs">
        Dégâts {formatModifierPercent(props.mods.dmgDealt)}
      </span>
      <span class="badge badge-neutral badge-xs">
        Subis {formatModifierPercent(props.mods.dmgTaken)}
      </span>
      <span class="badge badge-neutral badge-xs">
        Soins {formatModifierPercent(props.mods.healing)}
      </span>
      <span class="badge badge-neutral badge-xs">
        Boucliers {formatModifierPercent(props.mods.shielding)}
      </span>
      <span class="badge badge-info badge-xs">
        Haste {props.mods.abilityHaste} • +{props.mods.summonerHaste} Sum.
      </span>
    </div>
  );
}

function AugmentAiBadge(props: {
  readonly aiScore: AugmentScoreAdvice | undefined;
  readonly isAiPick: boolean;
}): JSX.Element {
  return (
    <Show when={props.aiScore}>
      {(ai) => (
        <div class="mt-1 flex flex-wrap items-center gap-1">
          <span
            class="badge badge-xs tabular-nums"
            classList={{
              "badge-secondary": props.isAiPick,
              "badge-outline badge-secondary": !props.isAiPick,
            }}
          >
            IA {ai().score.toFixed(1)}
          </span>
          <span class="truncate text-[10px] text-secondary/90">{ai().microReason}</span>
        </div>
      )}
    </Show>
  );
}

export function OfferedAugmentCard(props: {
  readonly augment: MayhemAugmentSnapshot;
  readonly evaluation: MayhemAugmentEvaluation | undefined;
  readonly aiScore: AugmentScoreAdvice | undefined;
  readonly isAiPick: boolean;
  readonly activeSlot: boolean;
  readonly isBest: boolean;
  readonly onFocusSlot: () => void;
  readonly onPick: () => void;
}): JSX.Element {
  return (
    <div
      class="flex flex-col justify-between rounded-box p-2 border transition-colors"
      classList={{
        "bg-success/15 border-success/60": props.isBest,
        "bg-primary/10 border-primary/50": !props.isBest && props.activeSlot,
        "bg-base-200/75 border-base-300": !props.isBest && !props.activeSlot,
      }}
    >
      <div>
        <div class="flex items-start justify-between gap-1">
          <button
            type="button"
            class="text-left text-xs font-semibold hover:underline"
            onClick={() => {
              props.onFocusSlot();
            }}
          >
            {props.augment.name}
          </button>
          <Show when={props.evaluation}>
            {(ev) => (
              <span
                class="badge badge-xs font-bold tabular-nums"
                classList={{
                  "badge-success": ev().score >= 8.0,
                  "badge-primary": ev().score >= 7.0 && ev().score < 8.0,
                  "badge-ghost": ev().score < 7.0,
                }}
              >
                {ev().tier} {ev().score.toFixed(1)}
              </span>
            )}
          </Show>
        </div>
        <p class="mt-0.5 text-[10px] text-base-content/60">{props.augment.tier}</p>
        <p class="mt-1 text-[11px] leading-snug text-base-content/75">
          {props.evaluation?.reason ?? props.augment.summary}
        </p>
        <AugmentAiBadge aiScore={props.aiScore} isAiPick={props.isAiPick} />
      </div>
      <div class="mt-2 flex items-center justify-between gap-1">
        <Show when={props.isBest}>
          <span class="text-[10px] font-semibold text-success">Meilleur choix</span>
        </Show>
        <button
          type="button"
          class="btn btn-xs btn-ghost ml-auto h-5 min-h-0 px-1.5 text-[10px]"
          onClick={() => {
            props.onPick();
          }}
        >
          Choisir
        </button>
      </div>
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
    <div class="space-y-1.5 rounded bg-base-200/60 p-2 border border-base-300/70">
      <div class="flex flex-wrap items-center gap-1.5">
        <span class="text-[11px] text-base-content/70">Saisie clavier slot :</span>
        <For each={[0, 1, 2]}>
          {(idx) => (
            <button
              type="button"
              class="btn btn-xs h-5 min-h-0 px-1.5"
              classList={{
                "btn-primary": props.activeSlot === idx,
                "btn-ghost": props.activeSlot !== idx,
              }}
              onClick={() => {
                props.onSelectSlot(idx);
              }}
            >
              #{idx + 1}
            </button>
          )}
        </For>
        <input
          type="text"
          value={props.query}
          placeholder="Rechercher une augment (Entrée)…"
          class="input input-bordered input-xs flex-1 min-w-36"
          onInput={(event) => {
            props.onQueryChange(event.currentTarget.value);
          }}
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
                class="btn btn-xs btn-outline h-6 min-h-0 text-[11px]"
                onClick={() => {
                  props.onPickResult(entry);
                }}
              >
                {entry.name} ({rarityLabel(entry.rarity)})
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
