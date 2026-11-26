import { createEffect, For, Show, type JSX } from "solid-js";

import { playObjectiveReminderTone, type AlertUrgency } from "../shared/audio";
import { formatGameTime } from "../shared/format";
import type { InGameState, ObjectiveTimerSnapshot } from "../shared/types";

interface ObjectivesWidgetProps {
  readonly game: InGameState;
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

function reminderTag(seconds: number): string {
  if (seconds === 0) {
    return "ACTIF";
  }
  if (seconds <= 10) {
    return "10s";
  }
  if (seconds <= 30) {
    return "30s";
  }
  if (seconds <= 60) {
    return "60s";
  }
  return "";
}

function ObjectiveRow(props: { readonly objective: ObjectiveTimerSnapshot }): JSX.Element {
  const sec = (): number => props.objective.secondsUntilSpawn;
  const tag = (): string => reminderTag(sec());

  return (
    <div
      class="flex items-center justify-between gap-2 rounded px-2 py-1 text-xs"
      classList={{
        "bg-error/15 border border-error/40": sec() > 0 && sec() <= 10,
        "bg-warning/15 border border-warning/35": sec() > 10 && sec() <= 30,
        "bg-info/10 border border-info/25": sec() > 30 && sec() <= 60,
        "bg-success/10 border border-success/30": sec() === 0,
      }}
    >
      <span class="truncate font-medium">{props.objective.name}</span>
      <div class="flex shrink-0 items-center gap-1.5 tabular-nums">
        <Show when={tag().length > 0}>
          <span
            class="badge badge-xs font-semibold"
            classList={{
              "badge-success": sec() === 0,
              "badge-error": sec() > 0 && sec() <= 10,
              "badge-warning": sec() > 10 && sec() <= 30,
              "badge-info": sec() > 30 && sec() <= 60,
            }}
          >
            {tag()}
          </span>
        </Show>
        <span class="font-semibold">
          {sec() === 0 ? props.objective.status : formatGameTime(sec())}
        </span>
      </div>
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
    <section class="scio-surface rounded-box p-3">
      <div class="flex items-center justify-between gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
          Objectifs épiques
        </span>
        <Show when={props.game.eventsSummary.dragonSoul}>
          {(soul) => <span class="badge badge-accent badge-xs">Âme : {soul()}</span>}
        </Show>
      </div>
      <div class="mt-2 space-y-1.5">
        <For each={props.game.objectives}>
          {(obj) => <ObjectiveRow objective={obj} />}
        </For>
      </div>
    </section>
  );
}
