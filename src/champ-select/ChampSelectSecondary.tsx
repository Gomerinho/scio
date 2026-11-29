import { For, Show, type JSX } from "solid-js";

import { AugmentIcon } from "../overlay/MayhemParts";
import {
  formatGamesCount,
  formatModifierPercent,
  formatPickRate,
  formatWinRate,
  isLowSample,
} from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type { AramBalanceModifiers, AugmentSynergy, ResolvedCounter } from "../shared/types";

export function CountersPanel(props: {
  readonly localChampion: string;
  readonly hasOpponent: boolean;
  readonly opponentName: string;
  readonly counters: readonly ResolvedCounter[];
}): JSX.Element {
  return (
    <div class="scio-panel space-y-3 p-4">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <Show
          when={props.hasOpponent}
          fallback={
            <div class="flex items-center gap-2">
              <GameIcon src={championIconUrl(props.localChampion)} label={props.localChampion} size={20} round />
              <span class="scio-label">
                Matchups de {props.localChampion} (sélectionnez un ennemi)
              </span>
            </div>
          }
        >
          <div class="flex items-center gap-2">
            <span class="scio-label">Counters contre</span>
            <GameIcon src={championIconUrl(props.opponentName)} label={props.opponentName} size={20} round />
            <span class="text-sm font-semibold text-error">{props.opponentName}</span>
          </div>
        </Show>
        <span class="text-[11px] text-muted">
          {props.hasOpponent
            ? "Les champions de ton pool sont encadrés en or."
            : "Clique un ennemi dans la draft pour voir les counters dédiés."}
        </span>
      </div>
      <Show
        when={props.counters.length > 0}
        fallback={<p class="text-sm text-base-content/60">Aucun counter disponible pour ce mode ou ce rôle.</p>}
      >
        <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <For each={props.counters}>
            {(counter) => (
              <div
                class="flex items-center gap-3 rounded-sm px-3 py-2"
                classList={{ "bg-accent/10 ring-1 ring-accent/60": counter.inPool, "bg-base-100 ring-1 ring-line": !counter.inPool }}
              >
                <GameIcon src={championIconUrl(counter.championName)} label={counter.championName} size={38} round />
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-1.5">
                    <span class="truncate text-sm font-semibold">{counter.championName}</span>
                    <Show when={isLowSample(counter.games)}>
                      <span class="shrink-0 rounded-sm bg-warning/15 px-1 text-[10px] font-semibold text-warning">
                        Échantillon faible
                      </span>
                    </Show>
                  </div>
                  <div class="flex flex-wrap items-center gap-x-1.5 text-[11px] text-muted tabular-nums">
                    <span>{formatGamesCount(counter.games)}</span>
                    <Show when={counter.pickRate > 0}>
                      <span>• {formatPickRate(counter.pickRate)} pick</span>
                    </Show>
                  </div>
                </div>
                <div class="text-right">
                  <div
                    class="text-sm font-bold tabular-nums"
                    classList={{ "text-success": counter.winRate >= 0.5, "text-warning": counter.winRate < 0.5 }}
                  >
                    {formatWinRate(counter.winRate)}
                  </div>
                  <Show when={counter.inPool}>
                    <div class="text-[10px] font-semibold tracking-wider text-accent">TON POOL</div>
                  </Show>
                </div>
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

function ModifierStat(props: { readonly label: string; readonly value: string; readonly tone: "good" | "bad" | "neutral" }): JSX.Element {
  return (
    <div class="rounded-sm bg-base-100 px-3 py-1.5 ring-1 ring-line">
      <div class="text-[10px] uppercase tracking-wider text-muted">{props.label}</div>
      <div
        class="text-sm font-bold tabular-nums"
        classList={{ "text-success": props.tone === "good", "text-error": props.tone === "bad" }}
      >
        {props.value}
      </div>
    </div>
  );
}

function tone(multiplier: number, lowerIsBetter = false): "good" | "bad" | "neutral" {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "neutral";
  }
  return (delta > 0) === lowerIsBetter ? "bad" : "good";
}

export function AramChampSelectSection(props: {
  readonly modifiers: AramBalanceModifiers | null;
  readonly synergies: readonly AugmentSynergy[];
}): JSX.Element {
  return (
    <div class="scio-panel space-y-4 p-4">
      <Show when={props.modifiers}>
        {(mods) => (
          <div class="space-y-2">
            <span class="scio-label">Équilibrage ARAM de ton champion</span>
            <div class="flex flex-wrap gap-2">
              <ModifierStat label="Dégâts infligés" value={formatModifierPercent(mods().dmgDealt)} tone={tone(mods().dmgDealt)} />
              <ModifierStat label="Dégâts subis" value={formatModifierPercent(mods().dmgTaken)} tone={tone(mods().dmgTaken, true)} />
              <ModifierStat label="Soins" value={formatModifierPercent(mods().healing)} tone={tone(mods().healing)} />
              <ModifierStat label="Boucliers" value={formatModifierPercent(mods().shielding)} tone={tone(mods().shielding)} />
              <ModifierStat label="Hâte" value={String(mods().abilityHaste)} tone="neutral" />
              <ModifierStat label="Hâte invocateur" value={`+${String(mods().summonerHaste)}`} tone="neutral" />
            </div>
          </div>
        )}
      </Show>
      <Show when={props.synergies.length > 0}>
        <div class="space-y-2">
          <span class="scio-label">Augments en synergie</span>
          <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            <For each={props.synergies.slice(0, 6)}>
              {(syn) => (
                <div class="flex gap-3 rounded-sm bg-base-100 p-2.5 ring-1 ring-line">
                  <AugmentIcon augment={{ id: syn.apiName, name: syn.name, tier: syn.tier }} size={36} />
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center justify-between gap-2">
                      <span class="truncate text-sm font-semibold">{syn.name}</span>
                      <span class="text-xs font-bold text-accent tabular-nums">{syn.synergyScore.toFixed(1)}</span>
                    </div>
                    <p class="mt-0.5 text-[11px] leading-snug text-base-content/65">{syn.reason}</p>
                  </div>
                </div>
              )}
            </For>
          </div>
        </div>
      </Show>
    </div>
  );
}
