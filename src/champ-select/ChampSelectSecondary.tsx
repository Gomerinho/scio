import { For, Show, type JSX } from "solid-js";

import {
  formatGamesCount,
  formatModifierPercent,
  formatPickRate,
  formatWinRate,
  isLowSample,
} from "../shared/format";
import { AugmentRankingPanel } from "../overlay/AugmentRanking";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type {
  AramBalanceModifiers,
  AugmentSynergy,
  BenchPick,
  ChampSelectBundle,
  ChampSelectState,
  ResolvedCounter,
} from "../shared/types";
import { BenchDetails } from "./BenchPanel";
import { tileClass } from "./tile";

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
              <span class="scio-label">{t("Matchups de")} {props.localChampion}</span>
            </div>
          }
        >
          <div class="flex items-center gap-2">
            <span class="scio-label">{t("Counters contre")}</span>
            <GameIcon src={championIconUrl(props.opponentName)} label={props.opponentName} size={20} round />
            <span class="text-sm font-semibold text-error">{props.opponentName}</span>
          </div>
        </Show>
        <span class="text-[11px] text-muted">
          {props.hasOpponent
            ? t("Ton pool est mis en avant.")
            : t("Clique un ennemi dans la draft pour voir les counters dédiés.")}
        </span>
      </div>
      <Show
        when={props.counters.length > 0}
        fallback={<p class="text-sm text-base-content/70">{t("Aucun counter disponible pour ce mode ou ce rôle.")}</p>}
      >
        <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <For each={props.counters}>
            {(counter) => (
              <div class={`flex items-center gap-3 ${tileClass(counter.inPool)}`}>
                <GameIcon src={championIconUrl(counter.championName)} label={counter.championName} size={38} round />
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-1.5">
                    <span class="truncate text-sm font-semibold">{counter.championName}</span>
                    <Show when={isLowSample(counter.games)}>
                      <span class="shrink-0 rounded-full bg-warning/15 px-1.5 text-[11px] font-semibold text-warning">
                        {t("Échantillon faible")}
                      </span>
                    </Show>
                  </div>
                  <div class="flex flex-wrap items-center gap-x-1.5 text-[11px] text-muted tabular-nums">
                    <span>{formatGamesCount(counter.games)}</span>
                    <Show when={counter.pickRate > 0}>
                      <span>· {formatPickRate(counter.pickRate)} {t("pick")}</span>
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
                    <div class="scio-label">{t("Ton pool")}</div>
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
    <div class={tileClass(false)}>
      <div class="scio-label">{t(props.label)}</div>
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

function AramChampSelectSection(props: {
  readonly modifiers: AramBalanceModifiers | null;
}): JSX.Element {
  return (
    <Show when={props.modifiers}>
      {(mods) => (
        <div class="scio-panel space-y-2 p-4">
          <span class="scio-label">{t("Équilibrage ARAM de ton champion")}</span>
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
  );
}

export function AramSections(props: {
  readonly isAram: boolean;
  readonly isMayhem: boolean;
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle | null;
  readonly bench: readonly BenchPick[];
}): JSX.Element {
  const augments = (): readonly AugmentSynergy[] => props.bundle?.meta.augmentSynergies ?? [];
  return (
    <>
      <Show when={props.isAram}>
        <BenchDetails bench={props.bench} />
        <AramChampSelectSection modifiers={props.bundle?.aramModifiers ?? null} />
      </Show>
      <Show when={props.isMayhem && augments().length > 0}>
        <AugmentRankingPanel champion={props.cs.localChampion} synergies={augments()} />
      </Show>
    </>
  );
}
