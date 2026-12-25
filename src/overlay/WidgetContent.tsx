import { createEffect, For, Match, Show, Switch, type JSX } from "solid-js";

import { playObjectiveReminderTone, type AlertUrgency } from "../shared/audio";
import { formatCooldown, formatWidgetLabel } from "../shared/format";
import { objectiveIconUrl } from "../shared/icons";
import type { ActiveTimerSnapshot, FocusCue, InGameState, MatchDecision, ObjectiveTimerSnapshot, OverlayConfig, OverlayInteractionMode, OverlayWidget } from "../shared/types";
import { GoldThreatWidget } from "./GoldThreatWidget";
import { HoverPanel } from "./OverlayLayoutChrome";
import { ItemAdvisorWidget, type ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import { MayhemWidget } from "./MayhemWidget";
import { SummonersWidget } from "./SummonersWidget";

const UPCOMING_WINDOW_SEC = 120;

export interface OverlayViewProps {
  readonly state: InGameState | null;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly config: OverlayConfig;
  readonly mode: OverlayInteractionMode;
  readonly hoveredWidget: OverlayWidget | null;
  readonly isStandaloneWindow: boolean;
  readonly onSelectTargetItem: (itemId: number | null) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
  readonly onUpdateOverlayConfig: (next: OverlayConfig) => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}

const spawnRank = (obj: ObjectiveTimerSnapshot): number => (obj.secondsUntilSpawn === 0 ? UPCOMING_WINDOW_SEC + 1 : obj.secondsUntilSpawn);

const upcomingObjectives = (game: InGameState): readonly ObjectiveTimerSnapshot[] =>
  game.objectives
    .filter((obj) => obj.secondsUntilSpawn <= UPCOMING_WINDOW_SEC)
    .toSorted((a, b) => spawnRank(a) - spawnRank(b));

function reminderLevel(seconds: number): AlertUrgency | null {
  if (seconds <= 0 || seconds > 60) { return null; }
  if (seconds <= 10) { return "t10"; }
  return seconds <= 30 ? "t30" : "t60";
}

function urgencyClass(seconds: number): string {
  if (seconds === 0) { return "text-[12px] text-success"; }
  if (seconds > 60) { return "text-[12px]"; }
  return `text-[16px] ${seconds <= 10 ? "bg-error text-error-content" : "bg-warning text-warning-content"}`;
}

function ObjectiveChip(props: { readonly objective: ObjectiveTimerSnapshot }): JSX.Element {
  const sec = (): number => props.objective.secondsUntilSpawn;
  const live = (): string => (props.objective.status.includes("/") ? props.objective.status.split(" ")[0] ?? "LIVE" : "LIVE");
  return (
    <div class="flex items-center gap-1" title={`${props.objective.name} : ${props.objective.status}`}>
      <img src={objectiveIconUrl(props.objective.name)} alt={props.objective.name} draggable={false} class="h-5 w-5" />
      <span class={`rounded-sm px-1.5 font-semibold leading-5 tabular-nums ${urgencyClass(sec())}`}>
        {sec() === 0 ? live() : formatCooldown(sec())}
      </span>
    </div>
  );
}

function ActiveTimerChip(props: { readonly timer: ActiveTimerSnapshot }): JSX.Element {
  const tone = (): string => (props.timer.favorsAlly ? "text-success" : "text-error");
  return (
    <div class="flex items-center gap-1" title={`${props.timer.label} : ${props.timer.favorsAlly ? "avantage allié" : "avantage ennemi"}`}>
      <Show when={props.timer.kind !== "inhibitor"} fallback={<span class="text-[12px] font-semibold whitespace-nowrap">{props.timer.label}</span>}>
        <img src={objectiveIconUrl(props.timer.label)} alt={props.timer.label} draggable={false} class="h-5 w-5" />
      </Show>
      <span class={`text-[12px] font-semibold leading-5 tabular-nums ${tone()}`}>
        {formatCooldown(props.timer.secondsRemaining)}
      </span>
    </div>
  );
}

function ObjectivesWidget(props: { readonly game: InGameState; readonly expanded: boolean; readonly soundAlerts: boolean }): JSX.Element {
  const prevSeconds = new Map<string, number>();
  let lastGameTime = 0;
  let lastChampion = "";

  createEffect(() => {
    const { gameTimeSec, activeChampion } = props.game;
    if (gameTimeSec < lastGameTime || activeChampion !== lastChampion) { prevSeconds.clear(); }
    lastGameTime = gameTimeSec;
    lastChampion = activeChampion;
    for (const obj of props.game.objectives) {
      const prev = prevSeconds.get(obj.name);
      const curr = obj.secondsUntilSpawn;
      prevSeconds.set(obj.name, curr);
      if (!props.soundAlerts || prev === undefined || curr >= prev) { continue; }
      const nextLevel = reminderLevel(curr);
      if (nextLevel !== null && nextLevel !== reminderLevel(prev)) { playObjectiveReminderTone(nextLevel); }
    }
  });

  return (
    <section class="scio-surface relative ml-auto flex w-fit max-w-full flex-wrap items-center justify-end gap-x-2 gap-y-1 rounded-box px-2 py-1">
      <Show when={upcomingObjectives(props.game).length + props.game.activeTimers.length === 0}>
        <span class="scio-label py-1">Objectifs</span>
      </Show>
      <For each={upcomingObjectives(props.game)}>{(obj) => <ObjectiveChip objective={obj} />}</For>
      <For each={props.game.activeTimers}>{(timer) => <ActiveTimerChip timer={timer} />}</For>
      <Show when={props.expanded && (props.game.objectives.length > 0 || props.game.activeTimers.length > 0)}>
        <HoverPanel
          class="pointer-events-none w-max"
          renderBody={() => (
            <>
              <For each={props.game.objectives}>
                {(obj) => (
                  <p class="flex gap-2 text-[10px] tabular-nums">
                    <span class="font-semibold">{obj.name}</span>
                    <span class="text-muted">{obj.status}</span>
                    <Show when={obj.secondsUntilSpawn > 0}><span class="ml-auto font-semibold">{formatCooldown(obj.secondsUntilSpawn)}</span></Show>
                  </p>
                )}
              </For>
              <For each={props.game.activeTimers}>
                {(timer) => (
                  <p class="flex gap-2 text-[10px] tabular-nums">
                    <span class="font-semibold">{timer.label}</span>
                    <span class="text-muted">{timer.kind === "inhibitor" ? "respawn" : "buff"}</span>
                    <span class="ml-auto font-semibold">{formatCooldown(timer.secondsRemaining)}</span>
                  </p>
                )}
              </For>
            </>
          )}
        />
      </Show>
    </section>
  );
}

export function isWidgetVisible(config: OverlayConfig, game: InGameState | null, widget: OverlayWidget, editing: boolean): boolean {
  if (!config.enabledWidgets.includes(widget)) { return false; }
  if (game === null) { return true; }
  if (widget === "objectives") { return editing || upcomingObjectives(game).length > 0 || game.activeTimers.length > 0; }
  return widget === "mayhem" ? game.aramModifiers !== null : true;
}

export function WidgetContent(props: {
  readonly widget: OverlayWidget;
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly interactive: boolean;
  readonly badges: boolean;
  readonly expanded: boolean;
  readonly onQuickAction: () => void;
  readonly onFlashCue: (cue: FocusCue | null) => void;
}): JSX.Element {
  return (
    <Show
      when={props.game}
      fallback={<section class="scio-surface rounded-box px-3 py-4 text-center"><span class="scio-label">{formatWidgetLabel(props.widget)}</span></section>}
    >
      {(game) => (
        <Switch>
          <Match when={props.widget === "goldDiff"}>
            <GoldThreatWidget game={game()} decision={props.viewProps.decision} expanded={props.expanded} />
          </Match>
          <Match when={props.widget === "objectives"}>
            <ObjectivesWidget game={game()} expanded={props.expanded} soundAlerts={props.viewProps.config.soundAlerts} />
          </Match>
          <Match when={props.widget === "items"}>
            <ItemAdvisorWidget
              game={game()}
              decision={props.viewProps.decision}
              ai={props.viewProps.ai}
              expanded={props.expanded}
              onSelectTarget={props.viewProps.onSelectTargetItem}
              onSelectPage={props.viewProps.onSelectBuildPage}
              onQuickAction={props.onQuickAction}
            />
          </Match>
          <Match when={props.widget === "summoners"}>
            <SummonersWidget
              game={game()}
              decision={props.viewProps.decision}
              expanded={props.expanded}
              soundAlerts={props.viewProps.config.soundAlerts}
              onQuickAction={props.onQuickAction}
              onFlashCue={props.onFlashCue}
            />
          </Match>
          <Match when={props.widget === "mayhem"}>
            <MayhemWidget
              game={game()}
              decision={props.viewProps.decision}
              aiProvider={props.viewProps.ai.provider}
              aiPrefsKey={props.viewProps.ai.prefsKey}
              interactive={props.interactive}
              badges={props.badges}
              expanded={props.expanded}
              showTopAugments
              onRerollAugments={props.viewProps.onRerollAugments}
            />
          </Match>
        </Switch>
      )}
    </Show>
  );
}
