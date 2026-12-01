import { createSignal, For, Match, Show, Switch, type JSX } from "solid-js";

import { AugmentRankingPanel } from "../overlay/AugmentRanking";
import { roleKey } from "../shared/icons";
import type { StatGroup } from "../shared/memory-types";
import type {
  AugmentSynergy,
  ChampSelectBundle,
  ChampSelectState,
  DraftCoach,
  FlashKey,
  GameMode,
  PoolRoleKey,
  RunePageRecommendation,
} from "../shared/types";
import {
  AramChampSelectSection,
  BuildOverviewCard,
  CountersPanel,
  DraftTeamColumn,
  RuneCard,
} from "./ChampSelectCards";
import { MatchupHero } from "./ChampSelectHero";
import { MatchupMemory } from "./MatchupMemory";
import { BenchPanel } from "./BenchPanel";
import { DraftCoachPanel } from "./DraftCoachPanel";

type ChampSelectTab = "build" | "counters" | "draft";

interface ChampSelectViewProps {
  readonly state: ChampSelectState | null;
  readonly gameMode: GameMode | null;
  readonly bundle: ChampSelectBundle | null;
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly choicePageId: string | null;
  readonly flashKey: FlashKey;
  readonly draftCoach: DraftCoach | null;
  readonly importingItemSet: boolean;
  readonly isLoadingScreen: boolean;
  readonly personalStats: StatGroup;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly onSelectRole: (role: PoolRoleKey | null) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onImportRunes: (page: RunePageRecommendation | null) => void;
  readonly onImportItemSet: (pageId: string | null) => Promise<boolean>;
  readonly onSetFlashKey: (key: FlashKey) => void;
  readonly onImportSpells: (spells: readonly [number, number]) => void;
}

function ViewTabs(props: {
  readonly tab: ChampSelectTab;
  readonly counterCount: number;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  return (
    <div class="flex gap-5 border-b border-line">
      <For each={[["build", "Build & runes"], ["counters", `Counters (${String(props.counterCount)})`], ["draft", "Draft Coach"]] as const}>
        {([id, label]) => (
          <button
            type="button"
            class="-mb-px border-b-2 pb-2 text-sm font-semibold transition-colors"
            classList={{
              "border-accent text-base-content": props.tab === id,
              "border-transparent text-base-content/55 hover:text-base-content": props.tab !== id,
            }}
            onClick={() => { props.onSelectTab(id); }}
          >
            {label}
          </button>
        )}
      </For>
    </div>
  );
}

function AramSections(props: {
  readonly isAram: boolean;
  readonly isMayhem: boolean;
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle | null;
}): JSX.Element {
  const augments = (): readonly AugmentSynergy[] => props.bundle?.meta.augmentSynergies ?? [];
  return (
    <>
      <Show when={props.isAram}>
        <AramChampSelectSection modifiers={props.bundle?.aramModifiers ?? null} />
      </Show>
      <Show when={props.isMayhem && augments().length > 0}>
        <AugmentRankingPanel champion={props.cs.localChampion} synergies={augments()} />
      </Show>
    </>
  );
}

function LaunchAlert(props: { readonly imminent: boolean; readonly checks: readonly string[] }): JSX.Element {
  return (
    <Show when={props.imminent && props.checks.length > 0}>
      <div role="status" class="rounded-sm border border-warning/40 bg-warning/10 px-3 py-2 text-xs text-warning">
        <For each={props.checks}>{(check) => <p>{check}</p>}</For>
      </div>
    </Show>
  );
}

function ChampSelectBundleTabs(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly viewProps: ChampSelectViewProps;
  readonly effectiveOpponent: string;
  readonly tab: ChampSelectTab;
  readonly isAram: boolean;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  return (
    <div class="space-y-3">
      <Show when={!props.isAram}>
        <ViewTabs tab={props.tab} counterCount={props.bundle.counters.length} onSelectTab={props.onSelectTab} />
      </Show>
      <Switch>
        <Match when={props.tab === "build" || props.isAram}>
          <BuildOverviewCard
            state={props.cs}
            bundle={props.bundle}
            choicePageId={props.viewProps.choicePageId}
            flashKey={props.viewProps.flashKey}
            importingItemSet={props.viewProps.importingItemSet}
            onSelectPage={props.viewProps.onSelectBuildPage}
            onImportItemSet={props.viewProps.onImportItemSet}
            onSetFlashKey={props.viewProps.onSetFlashKey}
            onImportSpells={props.viewProps.onImportSpells}
          />
        </Match>
        <Match when={props.tab === "draft" && !props.isAram}>
          <DraftCoachPanel coach={props.viewProps.draftCoach} />
        </Match>
        <Match when={props.tab === "counters" && !props.isAram}>
          <CountersPanel
            localChampion={props.cs.localChampion}
            hasOpponent={props.bundle.opponentId !== null}
            opponentName={props.effectiveOpponent}
            counters={props.bundle.counters}
          />
        </Match>
      </Switch>
    </div>
  );
}

function MatchupMemorySection(props: {
  readonly cs: ChampSelectState;
  readonly viewProps: ChampSelectViewProps;
  readonly isAram: boolean;
  readonly opponent: string;
}): JSX.Element {
  return (
    <Show when={!props.isAram && props.cs.localChampionId > 0 && (props.viewProps.bundle?.opponentId ?? null) !== null}>
      <MatchupMemory
        champion={props.cs.localChampion}
        opponent={props.opponent}
        stats={props.viewProps.personalStats}
      />
    </Show>
  );
}

function ActiveChampSelectBody(props: {
  readonly cs: ChampSelectState;
  readonly viewProps: ChampSelectViewProps;
  readonly tab: ChampSelectTab;
  readonly isAram: boolean;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  const effectiveOpponent = (): string =>
    props.viewProps.opponentOverride ?? props.viewProps.bundle?.opponentName ?? props.cs.detectedOpponent;
  const activeRole = (): PoolRoleKey | null =>
    props.viewProps.roleOverride ?? roleKey(props.viewProps.bundle?.resolvedRole ?? props.cs.assignedRole);

  return (
    <div class="space-y-4">
      <LaunchAlert imminent={props.cs.launchImminent} checks={props.viewProps.bundle?.launchChecks ?? []} />
      <MatchupHero
        cs={props.cs}
        gameMode={props.viewProps.gameMode}
        activeRole={activeRole()}
        opponent={effectiveOpponent()}
        opponentOverride={props.viewProps.opponentOverride}
        isAram={props.isAram}
        onResetOpponent={() => { props.viewProps.onSelectOpponent(null); }}
        onSelectRole={(role) => {
          if (role === activeRole()) {
            return;
          }
          props.viewProps.onSelectRole(role === roleKey(props.cs.assignedRole) ? null : role);
        }}
      />
      <MatchupMemorySection
        cs={props.cs}
        viewProps={props.viewProps}
        isAram={props.isAram}
        opponent={effectiveOpponent()}
      />
      <BenchPanel bench={props.viewProps.draftCoach?.bench ?? []} />
      <div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(300px,0.9fr)]">
        <div class="scio-panel py-3 lg:col-span-2">
          <div class="grid gap-x-4 gap-y-3 px-2 sm:grid-cols-2">
            <DraftTeamColumn side="ally" picks={props.cs.allies} highlightChampion="" selectable={false} />
            <DraftTeamColumn
              side="enemy"
              picks={props.cs.enemies}
              highlightChampion={effectiveOpponent()}
              selectable={!props.isAram}
              onSelectChampion={(champ) => {
                props.viewProps.onSelectOpponent(champ === props.cs.detectedOpponent ? null : champ);
              }}
            />
          </div>
        </div>
        <RuneCard
          state={props.cs}
          resolvedRole={props.viewProps.bundle?.resolvedRole ?? props.cs.assignedRole}
          runePages={props.viewProps.bundle?.runePages ?? []}
          onImportRunes={props.viewProps.onImportRunes}
        />
      </div>
      <AramSections isAram={props.isAram} isMayhem={props.viewProps.gameMode === "aramMayhem"} cs={props.cs} bundle={props.viewProps.bundle} />
      <Show when={props.viewProps.bundle}>
        {(bundle) => (
          <ChampSelectBundleTabs
            cs={props.cs}
            bundle={bundle()}
            viewProps={props.viewProps}
            effectiveOpponent={effectiveOpponent()}
            tab={props.tab}
            isAram={props.isAram}
            onSelectTab={props.onSelectTab}
          />
        )}
      </Show>
    </div>
  );
}

export function ChampSelectView(props: ChampSelectViewProps): JSX.Element {
  const [tab, setTab] = createSignal<ChampSelectTab>("build");
  const isAramMode = (): boolean =>
    props.gameMode === "aram" || props.gameMode === "aramMayhem";

  return (
    <Show
      when={props.state}
      fallback={
        <div class="scio-panel px-6 py-14 text-center">
          <div>
            <h2 class="text-base font-semibold">
              {props.isLoadingScreen
                ? "Chargement de la partie"
                : "Pas de sélection des champions en cours"}
            </h2>
            <p class="mt-1 text-sm text-base-content/60">
              {props.isLoadingScreen
                ? "L'overlay s'affichera tout seul dès ton arrivée sur la carte."
                : "Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection."}
            </p>
          </div>
        </div>
      }
    >
      {(cs) => (
        <ActiveChampSelectBody
          cs={cs()}
          viewProps={props}
          tab={tab()}
          isAram={isAramMode()}
          onSelectTab={(next) => { setTab(next); }}
        />
      )}
    </Show>
  );
}
