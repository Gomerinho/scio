import { For, Match, Show, Switch, type JSX } from "solid-js";

import { roleKey } from "../shared/icons";
import type { StatGroup } from "../shared/memory-types";
import type {
  ChampSelectBundle,
  ChampSelectState,
  DraftCoach,
  FlashKey,
  GameMode,
  PoolRoleKey,
} from "../shared/types";
import { BuildCard } from "./BuildCard";
import { MatchupHero } from "./ChampSelectHero";
import { AramSections, CountersPanel } from "./ChampSelectSecondary";
import { DraftCoachPanel } from "./DraftCoachPanel";
import { RuneCard } from "./RuneCard";

export type ChampSelectTab = "build" | "counters" | "draft";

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
}

const TAB_LABELS: readonly (readonly [ChampSelectTab, string])[] = [
  ["build", "Build & runes"],
  ["counters", "Counters"],
  ["draft", "Draft coach"],
];

export function ChampSelectTabs(props: {
  readonly tab: ChampSelectTab;
  readonly counterCount: number;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  return (
    <div role="tablist" class="flex shrink-0 gap-0.5 rounded-full border border-line bg-panel p-[3px]">
      <For each={TAB_LABELS}>
        {([id, label]) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.tab === id}
            class="inline-flex h-7 items-center gap-1.5 rounded-full px-[13px] text-[13px] font-semibold transition-colors"
            classList={{
              "bg-base-300 text-base-content ring-1 ring-frame ring-inset": props.tab === id,
              "text-base-content/70 hover:text-base-content": props.tab !== id,
            }}
            onClick={() => { props.onSelectTab(id); }}
          >
            {label}
            <Show when={id === "counters"}>
              <span class="text-muted tabular-nums">{props.counterCount}</span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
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

function BuildTab(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly viewProps: ChampSelectViewProps;
  readonly opponent: string | null;
}): JSX.Element {
  return (
    <div class="grid items-start gap-3.5 lg:grid-cols-[minmax(0,1fr)_330px]">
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
        opponent={props.opponent}
        stats={props.viewProps.personalStats}
        onSelect={props.viewProps.onSelectRunePage}
      />
    </div>
  );
}

function ChampSelectBundleTabs(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly viewProps: ChampSelectViewProps;
  readonly effectiveOpponent: string;
  readonly tab: ChampSelectTab;
  readonly isAram: boolean;
}): JSX.Element {
  const hasOpponent = (): boolean => !props.isAram && props.bundle.opponentId !== null;
  return (
    <Switch>
      <Match when={props.tab === "build" || props.isAram}>
        <BuildTab
          cs={props.cs}
          bundle={props.bundle}
          viewProps={props.viewProps}
          opponent={hasOpponent() ? props.effectiveOpponent : null}
        />
        <AramSections
          isAram={props.isAram}
          isMayhem={props.viewProps.gameMode === "aramMayhem"}
          cs={props.cs}
          bundle={props.bundle}
          bench={props.viewProps.draftCoach?.bench ?? []}
        />
      </Match>
      <Match when={props.tab === "draft"}>
        <DraftCoachPanel coach={props.viewProps.draftCoach} />
      </Match>
      <Match when={props.tab === "counters"}>
        <CountersPanel
          localChampion={props.cs.localChampion}
          hasOpponent={props.bundle.opponentId !== null}
          opponentName={props.effectiveOpponent}
          counters={props.bundle.counters}
        />
      </Match>
    </Switch>
  );
}

function ActiveChampSelectBody(props: {
  readonly cs: ChampSelectState;
  readonly viewProps: ChampSelectViewProps;
  readonly tab: ChampSelectTab;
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
            tab={props.tab}
            isAram={props.isAram}
          />
        )}
      </Show>
    </div>
  );
}

export function isAramMode(gameMode: GameMode | null): boolean {
  return gameMode === "aram" || gameMode === "aramMayhem";
}

export function ChampSelectView(props: ChampSelectViewProps): JSX.Element {
  return (
    <Show when={props.state}>
      {(cs) => (
        <ActiveChampSelectBody
          cs={cs()}
          viewProps={props}
          tab={props.tab}
          isAram={isAramMode(props.gameMode)}
        />
      )}
    </Show>
  );
}
