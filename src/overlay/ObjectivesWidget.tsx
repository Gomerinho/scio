import { createEffect, For, Show, type JSX } from "solid-js";

import { playObjectiveReminderTone, type AlertUrgency } from "../shared/audio";
import { formatCooldown } from "../shared/format";
import { objectiveIconUrl } from "../shared/icons";
import type { ActiveTimerSnapshot } from "../shared/tempo-types";
import type { InGameState, ObjectiveTimerSnapshot } from "../shared/types";
import { HoverPanel } from "./HoverPanel";

interface ObjectivesWidgetProps {
  readonly game: InGameState;
  readonly expanded: boolean;
  readonly soundAlerts: boolean;
}

function reminderLevel(seconds: number): AlertUrgency | null {
  if (seconds <= 0 || seconds > 60) {
    return null;
  }
  if (seconds <= 10) {
    return "t10";
  }
  if (seconds <= 30) {
    return "t30";
  }
  return "t60";
}

function urgencyClass(seconds: number): string {
  if (seconds === 0) {
    return "bg-success/20 text-success ring-success/60";
  }
  if (seconds <= 10) {
    return "bg-error/25 text-error ring-error/70";
  }
  if (seconds <= 30) {
    return "bg-warning/20 text-warning ring-warning/60";
  }
  if (seconds <= 60) {
    return "bg-info/15 text-info ring-info/50";
  }
  return "text-base-content/85 ring-transparent";
}

const UPCOMING_WINDOW_SEC = 120;

export function upcomingObjectives(game: InGameState): readonly ObjectiveTimerSnapshot[] {
  return game.objectives.filter((obj) => obj.secondsUntilSpawn <= UPCOMING_WINDOW_SEC);
}

function liveLabel(status: string): string {
  return status.includes("/") ? status.split(" ")[0] ?? "LIVE" : "LIVE";
}

function ObjectiveChip(props: { readonly objective: ObjectiveTimerSnapshot }): JSX.Element {
  const sec = (): number => props.objective.secondsUntilSpawn;

  return (
    <div class="flex items-center gap-1" title={`${props.objective.name} — ${props.objective.status}`}>
      <img
        src={objectiveIconUrl(props.objective.name)}
        alt={props.objective.name}
        draggable={false}
        class="h-[22px] w-[22px]"
      />
      <span class={`rounded-sm px-1 text-[11px] font-bold leading-[18px] tabular-nums ring-1 ${urgencyClass(sec())}`}>
        {sec() === 0 ? liveLabel(props.objective.status) : formatCooldown(sec())}
      </span>
    </div>
  );
}

function activeTimerTone(timer: ActiveTimerSnapshot): string {
  return timer.favorsAlly ? "bg-success/20 text-success ring-success/60" : "bg-error/20 text-error ring-error/60";
}

function ActiveTimerChip(props: { readonly timer: ActiveTimerSnapshot }): JSX.Element {
  return (
    <div class="flex items-center gap-1" title={`${props.timer.label} — ${props.timer.favorsAlly ? "avantage allié" : "avantage ennemi"}`}>
      <Show
        when={props.timer.kind !== "inhibitor"}
        fallback={<span class="text-[10px] font-semibold text-base-content/85">{props.timer.label}</span>}
      >
        <img src={objectiveIconUrl(props.timer.label)} alt={props.timer.label} draggable={false} class="h-[22px] w-[22px]" />
      </Show>
      <span class={`rounded-sm px-1 text-[11px] font-bold leading-[18px] tabular-nums ring-1 ${activeTimerTone(props.timer)}`}>
        {formatCooldown(props.timer.secondsRemaining)}
      </span>
    </div>
  );
}

export function ObjectivesWidget(props: ObjectivesWidgetProps): JSX.Element {
  const prevSeconds = new Map<string, number>();
  let lastGameTime = 0;
  let lastChampion = "";

  createEffect(() => {
    const gameTime = props.game.gameTimeSec;
    const champion = props.game.activeChampion;
    if (gameTime < lastGameTime || champion !== lastChampion) {
      prevSeconds.clear();
    }
    lastGameTime = gameTime;
    lastChampion = champion;

    for (const obj of props.game.objectives) {
      const prev = prevSeconds.get(obj.name);
      const curr = obj.secondsUntilSpawn;
      prevSeconds.set(obj.name, curr);

      if (!props.soundAlerts || prev === undefined || curr >= prev) {
        continue;
      }
      const nextLevel = reminderLevel(curr);
      const prevLevel = reminderLevel(prev);
      if (nextLevel !== null && nextLevel !== prevLevel) {
        playObjectiveReminderTone(nextLevel);
      }
    }
  });

  return (
    <section class="scio-surface relative ml-auto flex w-fit max-w-full items-center gap-2.5 rounded-box px-2 py-1">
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
                  <p class="text-[11px] tabular-nums">
                    <span class="font-semibold">{obj.name}</span>
                    <span class="text-base-content/70"> — {obj.status}</span>
                    <Show when={obj.secondsUntilSpawn > 0}>
                      <span class="font-semibold"> {formatCooldown(obj.secondsUntilSpawn)}</span>
                    </Show>
                  </p>
                )}
              </For>
              <For each={props.game.activeTimers}>
                {(timer) => (
                  <p class="text-[11px] tabular-nums">
                    <span class="font-semibold">{timer.label}</span>
                    <span class="text-base-content/70"> — {timer.kind === "inhibitor" ? "respawn" : "buff"}</span>
                    <span class="font-semibold"> {formatCooldown(timer.secondsRemaining)}</span>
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
