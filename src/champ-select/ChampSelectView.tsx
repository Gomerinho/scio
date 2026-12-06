import { For, Match, Show, Switch, type JSX } from "solid-js";

import { AugmentRankingPanel } from "../overlay/AugmentRanking";
import { t } from "../shared/i18n";
import { roleKey } from "../shared/icons";
import type { ChampSelectBundle, ChampSelectState, DraftCoach, FlashKey, GameMode, PoolRoleKey, StatGroup } from "../shared/types";
import { BenchDetails } from "./BenchPanel";
import { BuildCard } from "./BuildCard";
import { MatchupHero } from "./ChampSelectHero";
import { DraftPanel } from "./DraftCoachPanel";
import { RuneCard } from "./RuneCard";

export type ChampSelectTab = "build" | "draft" | "bench" | "augments";
interface TabSegment { readonly id: ChampSelectTab; readonly label: string; readonly count?: number; readonly hint?: string }

export function isAramMode(gameMode: GameMode | null): boolean {
  return gameMode === "aram" || gameMode === "aramMayhem";
}

export function champSelectSegments(
  gameMode: GameMode | null,
  bundle: ChampSelectBundle,
  coach: DraftCoach | null,
): readonly TabSegment[] {
  const build: TabSegment = { id: "build", label: t("Build & runes") };
  if (!isAramMode(gameMode)) {
    return [build, { id: "draft", label: t("Draft"), count: bundle.counters.length, hint: `${String(bundle.counters.length)} ${t("counters méta de ton vis-à-vis")}` }];
  }
  const bench: TabSegment = { id: "bench", label: t("Banc ARAM"), count: coach?.bench.length ?? 0 };
  const augments = bundle.meta.augmentSynergies.length > 0 && gameMode === "aramMayhem";
  return augments ? [build, bench, { id: "augments", label: t("Augments") }] : [build, bench];
}

export function visibleTab(segments: readonly TabSegment[], wanted: ChampSelectTab): ChampSelectTab {
  return segments.some((segment) => segment.id === wanted) ? wanted : "build";
}

interface ChampSelectViewProps {
  readonly tab: ChampSelectTab;
  readonly state: ChampSelectState | null;
  readonly gameMode: GameMode | null;
  readonly bundle: ChampSelectBundle | null;
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly choicePageId: string | null;
  readonly flashKey: FlashKey;
  readonly draftCoach: DraftCoach | null;
  readonly runePageIdx: number;
  readonly personalStats: StatGroup;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly onSelectRole: (role: PoolRoleKey | null) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onSelectRunePage: (idx: number) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
  readonly onOpenPool: () => void;
}

function LaunchAlert(props: { readonly imminent: boolean; readonly checks: readonly string[] }): JSX.Element {
  return (
    <Show when={props.imminent && props.checks.length > 0}>
      <div role="status" class="rounded-[10px] border border-warning/40 bg-warning/10 px-3 py-2 text-xs text-warning">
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
  readonly isAram: boolean;
}): JSX.Element {
  const tab = (): ChampSelectTab =>
    visibleTab(champSelectSegments(props.viewProps.gameMode, props.bundle, props.viewProps.draftCoach), props.viewProps.tab);
  const hasOpponent = (): boolean => !props.isAram && props.bundle.opponentId !== null;
  return (
    <Switch>
      <Match when={tab() === "build"}>
        <div class="grid gap-3.5 md:grid-cols-[minmax(0,1fr)_288px] lg:grid-cols-[minmax(0,1fr)_330px]">
          <BuildCard
            bundle={props.bundle}
            choicePageId={props.viewProps.choicePageId}
            flashKey={props.viewProps.flashKey}
            onSelectPage={props.viewProps.onSelectBuildPage}
            onSetFlashKey={props.viewProps.onSetFlashKey}
          />
          <RuneCard
            state={props.cs}
            runePages={props.bundle.runePages}
            selectedIdx={props.viewProps.runePageIdx}
            opponent={hasOpponent() ? props.effectiveOpponent : null}
            stats={props.viewProps.personalStats}
            onSelect={props.viewProps.onSelectRunePage}
          />
        </div>
      </Match>
      <Match when={tab() === "draft"}>
        <DraftPanel
          coach={props.viewProps.draftCoach}
          opponentName={hasOpponent() ? props.effectiveOpponent : null}
          counters={props.bundle.counters}
          onOpenPool={props.viewProps.onOpenPool}
        />
      </Match>
      <Match when={tab() === "bench"}>
        <BenchDetails bench={props.viewProps.draftCoach?.bench ?? []} />
      </Match>
      <Match when={tab() === "augments"}>
        <AugmentRankingPanel champion={props.cs.localChampion} synergies={props.bundle.meta.augmentSynergies} />
      </Match>
    </Switch>
  );
}

function ActiveChampSelectBody(props: {
  readonly cs: ChampSelectState;
  readonly viewProps: ChampSelectViewProps;
  readonly isAram: boolean;
}): JSX.Element {
  const effectiveOpponent = (): string =>
    props.viewProps.opponentOverride ?? props.viewProps.bundle?.opponentName ?? props.cs.detectedOpponent;
  const activeRole = (): PoolRoleKey | null =>
    props.viewProps.roleOverride ?? roleKey(props.viewProps.bundle?.resolvedRole ?? props.cs.assignedRole);

  return (
    <div class="space-y-3.5">
      <LaunchAlert imminent={props.cs.launchImminent} checks={props.viewProps.bundle?.launchChecks ?? []} />
      <MatchupHero
        cs={props.cs}
        bundle={props.viewProps.bundle}
        activeRole={activeRole()}
        opponent={effectiveOpponent()}
        isAram={props.isAram}
        bench={props.viewProps.draftCoach?.bench ?? []}
        aramModifiers={props.viewProps.bundle?.aramModifiers ?? null}
        onSelectOpponent={props.viewProps.onSelectOpponent}
        onSelectRole={(role) => {
          if (role === activeRole()) {
            return;
          }
          props.viewProps.onSelectRole(role === roleKey(props.cs.assignedRole) ? null : role);
        }}
      />
      <Show when={props.viewProps.bundle}>
        {(bundle) => (
          <ChampSelectBundleTabs
            cs={props.cs}
            bundle={bundle()}
            viewProps={props.viewProps}
            effectiveOpponent={effectiveOpponent()}
            isAram={props.isAram}
          />
        )}
      </Show>
    </div>
  );
}

export function ChampSelectView(props: ChampSelectViewProps): JSX.Element {
  return (
    <Show when={props.state}>
      {(cs) => (
        <ActiveChampSelectBody
          cs={cs()}
          viewProps={props}
          isAram={isAramMode(props.gameMode)}
        />
      )}
    </Show>
  );
}
