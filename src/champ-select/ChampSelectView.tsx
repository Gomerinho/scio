import { Match, Show, Switch, type JSX } from "solid-js";

import { AugmentCard } from "../explorer/AugmentCard";
import { t } from "../shared/i18n";
import { roleKey } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import type { ChampSelectBundle, ChampSelectState, DraftCoach, GameMode, PoolRoleKey, StatGroup } from "../shared/types";
import { BenchDetails } from "./BenchPanel";
import { BuildTab, type BuildChoices } from "./BuildTab";
import { DraftPortrait, LaunchAlert, TeamsRow } from "./ChampSelectHero";
import { DraftPanel } from "./DraftCoachPanel";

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

interface ChampSelectViewProps extends BuildChoices {
  readonly tab: ChampSelectTab;
  readonly state: ChampSelectState | null;
  readonly gameMode: GameMode | null;
  readonly bundle: ChampSelectBundle | null;
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly draftCoach: DraftCoach | null;
  readonly personalStats: StatGroup;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly onSelectRole: (role: PoolRoleKey | null) => void;
  readonly onOpenPool: () => void;
}

function ChampSelectBundleTabs(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly view: ChampSelectViewProps;
  readonly opponent: string | null;
}): JSX.Element {
  const tab = (): ChampSelectTab => visibleTab(champSelectSegments(props.view.gameMode, props.bundle, props.view.draftCoach), props.view.tab);
  return (
    <Switch>
      <Match when={tab() === "build"}><BuildTab cs={props.cs} bundle={props.bundle} choices={props.view} opponent={props.opponent} /></Match>
      <Match when={tab() === "draft"}>
        <DraftPanel coach={props.view.draftCoach} opponentName={props.opponent} counters={props.bundle.counters} cs={props.cs} onOpenPool={props.view.onOpenPool} />
      </Match>
      <Match when={tab() === "bench"}><BenchDetails bench={props.view.draftCoach?.bench ?? []} /></Match>
      <Match when={tab() === "augments"}><AugmentCard augments={props.bundle.meta.augmentSynergies} full /></Match>
    </Switch>
  );
}

function ActiveChampSelectBody(props: {
  readonly cs: ChampSelectState;
  readonly view: ChampSelectViewProps;
  readonly isAram: boolean;
}): JSX.Element {
  const opponent = (): string => props.view.opponentOverride ?? props.view.bundle?.opponentName ?? props.cs.detectedOpponent;
  const known = (): string | null => (props.isAram || (props.view.bundle?.opponentId ?? null) === null ? null : opponent());
  const activeRole = (): PoolRoleKey | null => props.view.roleOverride ?? roleKey(props.view.bundle?.resolvedRole ?? props.cs.assignedRole);
  return (
    <div class="space-y-8">
      <LaunchAlert imminent={props.cs.launchImminent} checks={props.view.bundle?.launchChecks ?? []} />
      <DraftPortrait
        cs={props.cs} bundle={props.view.bundle} activeRole={activeRole()} opponent={opponent()} isAram={props.isAram}
        record={known() === null ? null : findWinRate(props.view.personalStats.matchups, props.cs.localChampion, opponent())}
        onSelectRole={(role) => {
          if (role !== activeRole()) { props.view.onSelectRole(role === roleKey(props.cs.assignedRole) ? null : role); }
        }}
      />
      <TeamsRow cs={props.cs} opponent={opponent()} isAram={props.isAram} onSelectOpponent={props.view.onSelectOpponent} />
      <Show when={props.view.bundle}>
        {(bundle) => <ChampSelectBundleTabs cs={props.cs} bundle={bundle()} view={props.view} opponent={known()} />}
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
          view={props}
          isAram={isAramMode(props.gameMode)}
        />
      )}
    </Show>
  );
}
