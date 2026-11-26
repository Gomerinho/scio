import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent, formatWinRate } from "../shared/format";
import type { AramBalanceModifiers, AugmentSynergy, ResolvedCounter } from "../shared/types";

export function CountersPanel(props: {
  readonly opponentName: string;
  readonly counters: readonly ResolvedCounter[];
}): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <div class="flex items-center justify-between">
          <p class="text-xs font-semibold uppercase tracking-wider text-base-content/65">
            Counters contre {props.opponentName}
          </p>
          <span class="text-[11px] text-base-content/60">
            Ton Champion Pool est mis en avant
          </span>
        </div>

        <Show
          when={props.counters.length > 0}
          fallback={
            <p class="text-xs text-base-content/65">
              Aucun counter disponible pour ce mode ou ce rôle.
            </p>
          }
        >
          <div class="grid gap-2 sm:grid-cols-2">
            <For each={props.counters}>
              {(counter) => (
                <div
                  class="flex items-center justify-between rounded-box px-3 py-2 text-xs border"
                  classList={{
                    "bg-primary/15 border-primary/50": counter.inPool,
                    "bg-base-100 border-base-300": !counter.inPool,
                  }}
                >
                  <div class="flex items-center gap-2">
                    <span class="font-semibold">{counter.championName}</span>
                    <Show when={counter.inPool}>
                      <span class="badge badge-primary badge-xs">Mon Pool</span>
                    </Show>
                  </div>
                  <div class="flex items-center gap-2 tabular-nums">
                    <span
                      class="font-semibold"
                      classList={{
                        "text-success": counter.winRate >= 0.5,
                        "text-warning": counter.winRate < 0.5,
                      }}
                    >
                      {formatWinRate(counter.winRate)}
                    </span>
                    <span class="text-[11px] text-base-content/55">{counter.games}g</span>
                  </div>
                </div>
              )}
            </For>
          </div>
        </Show>
      </div>
    </div>
  );
}

export function AramChampSelectSection(props: {
  readonly modifiers: AramBalanceModifiers | null;
  readonly synergies: readonly AugmentSynergy[];
}): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <p class="text-xs font-semibold uppercase tracking-wider text-base-content/65">
          ARAM / Mayhem — Équilibrage &amp; Synergies d&apos;Augments
        </p>
        <Show when={props.modifiers}>
          {(mods) => (
            <div class="flex flex-wrap gap-2 text-xs tabular-nums">
              <span class="badge badge-neutral">
                Dégâts {formatModifierPercent(mods().dmgDealt)}
              </span>
              <span class="badge badge-neutral">
                Subis {formatModifierPercent(mods().dmgTaken)}
              </span>
              <span class="badge badge-neutral">
                Soins {formatModifierPercent(mods().healing)}
              </span>
              <span class="badge badge-neutral">
                Boucliers {formatModifierPercent(mods().shielding)}
              </span>
              <span class="badge badge-neutral">Haste {mods().abilityHaste}</span>
              <span class="badge badge-info">+{mods().summonerHaste} Summoner Haste</span>
            </div>
          )}
        </Show>

        <Show when={props.synergies.length > 0}>
          <div class="grid gap-2 sm:grid-cols-3">
            <For each={props.synergies.slice(0, 6)}>
              {(syn) => (
                <div class="rounded-box bg-base-100 p-2.5 border border-base-300">
                  <div class="flex items-center justify-between gap-1 text-xs">
                    <span class="font-semibold">{syn.name}</span>
                    <span class="badge badge-accent badge-xs tabular-nums">
                      {syn.tier} {syn.synergyScore.toFixed(1)}
                    </span>
                  </div>
                  <p class="mt-1 text-[11px] text-base-content/70">{syn.reason}</p>
                </div>
              )}
            </For>
          </div>
        </Show>
      </div>
    </div>
  );
}
