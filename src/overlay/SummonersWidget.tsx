import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";

import { formatCooldown } from "../shared/format";
import type {
  EnemySummonerCooldowns,
  InGameState,
  MatchDecision,
  SummonerSpellCooldown,
} from "../shared/types";

interface SummonersWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly onQuickAction: () => void;
}

interface ActiveSpellTimer {
  readonly expiresAtMs: number;
  readonly totalSec: number;
}

interface TimerControls {
  readonly remainingFor: (champion: string, index: number) => number;
  readonly start: (champion: string, index: number, cdSec: number) => void;
  readonly adjust: (champion: string, index: number, deltaSec: number) => void;
  readonly reset: (champion: string, index: number) => void;
}

function spellTimerKey(champion: string, index: number): string {
  return `${champion}#${String(index)}`;
}

function hasteBadgeLabel(enemy: EnemySummonerCooldowns): string {
  const tags: string[] = [];
  if (enemy.hasLucidityBoots) {
    tags.push("Luc.");
  }
  if (enemy.hasCosmicInsight) {
    tags.push("Cosm.");
  }
  if (enemy.aramHaste > 0) {
    tags.push(`+${String(enemy.aramHaste)}`);
  }
  return tags.join(" ");
}

function pruneExpiredTimers(
  prev: Readonly<Record<string, ActiveSpellTimer>>,
  now: number,
): Readonly<Record<string, ActiveSpellTimer>> {
  let changed = false;
  const next: Record<string, ActiveSpellTimer> = {};
  for (const [key, value] of Object.entries(prev)) {
    if (value.expiresAtMs > now) {
      next[key] = value;
    } else {
      changed = true;
    }
  }
  return changed ? next : prev;
}

function useSummonerTimers(
  getGame: () => InGameState,
  onQuickAction: () => void,
): TimerControls {
  const [timers, setTimers] = createSignal<Readonly<Record<string, ActiveSpellTimer>>>({});
  const [nowMs, setNowMs] = createSignal(Date.now());
  let lastMatchKey = "";
  let lastGameTime = 0;

  createEffect(() => {
    const game = getGame();
    const matchKey = `${game.activeChampion}:${String(game.players.length)}`;
    if (matchKey !== lastMatchKey || game.gameTimeSec < lastGameTime) {
      lastMatchKey = matchKey;
      setTimers({});
    }
    lastGameTime = game.gameTimeSec;
  });

  createEffect(() => {
    const hasRunning = Object.values(timers()).some((entry) => entry.expiresAtMs > Date.now());
    if (!hasRunning) {
      return;
    }
    const id = window.setInterval(() => {
      const now = Date.now();
      setNowMs(now);
      setTimers((prev) => pruneExpiredTimers(prev, now));
    }, 100);
    onCleanup(() => {
      window.clearInterval(id);
    });
  });

  return {
    remainingFor: (champion, index) => {
      const entry = timers()[spellTimerKey(champion, index)];
      return entry === undefined ? 0 : Math.max(0, (entry.expiresAtMs - nowMs()) / 1000);
    },
    start: (champion, index, cdSec) => {
      const now = Date.now();
      setNowMs(now);
      setTimers((prev) => ({
        ...prev,
        [spellTimerKey(champion, index)]: { expiresAtMs: now + cdSec * 1000, totalSec: cdSec },
      }));
      onQuickAction();
    },
    adjust: (champion, index, deltaSec) => {
      const key = spellTimerKey(champion, index);
      const now = Date.now();
      setNowMs(now);
      setTimers((prev) => {
        const entry = prev[key];
        if (entry === undefined) {
          return prev;
        }
        const nextExpires = entry.expiresAtMs + deltaSec * 1000;
        if (nextExpires <= now) {
          const rest = { ...prev };
          delete rest[key];
          return rest;
        }
        return { ...prev, [key]: { ...entry, expiresAtMs: nextExpires } };
      });
    },
    reset: (champion, index) => {
      const key = spellTimerKey(champion, index);
      setTimers((prev) => {
        if (!(key in prev)) {
          return prev;
        }
        const rest = { ...prev };
        delete rest[key];
        return rest;
      });
    },
  };
}

function SpellButton(props: {
  readonly spell: SummonerSpellCooldown;
  readonly remainingSec: number;
  readonly onStart: () => void;
  readonly onMinusTen: () => void;
  readonly onReset: () => void;
}): JSX.Element {
  const running = (): boolean => props.remainingSec > 0;

  return (
    <div class="flex items-center gap-1">
      <button
        type="button"
        title="Clic gauche : lancer • Clic droit : réinitialiser"
        class="btn btn-xs h-6 min-h-0 flex-1 justify-between px-1.5 text-[11px] tabular-nums"
        classList={{
          "btn-error": running(),
          "btn-ghost border border-base-300/70": !running(),
        }}
        onClick={() => {
          props.onStart();
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          props.onReset();
        }}
      >
        <span class="truncate">{props.spell.name}</span>
        <span class="font-bold">
          {running() ? formatCooldown(props.remainingSec) : `${String(props.spell.realCooldownSec)}s`}
        </span>
      </button>
      <Show when={running()}>
        <button
          type="button"
          class="btn btn-xs btn-outline h-6 min-h-0 px-1 text-[10px] tabular-nums"
          onClick={() => {
            props.onMinusTen();
          }}
        >
          -10s
        </button>
      </Show>
    </div>
  );
}

function EnemySummonerRow(props: {
  readonly enemy: EnemySummonerCooldowns;
  readonly controls: TimerControls;
}): JSX.Element {
  return (
    <div class="space-y-1">
      <div class="flex items-center justify-between text-[11px]">
        <span class="font-semibold">{props.enemy.champion}</span>
        <Show when={props.enemy.totalSummonerHaste > 0}>
          <span class="badge badge-info badge-outline badge-xs tabular-nums">
            {hasteBadgeLabel(props.enemy)}
          </span>
        </Show>
      </div>
      <div class="grid grid-cols-2 gap-1.5">
        <SpellButton
          spell={props.enemy.spells[0]}
          remainingSec={props.controls.remainingFor(props.enemy.champion, 0)}
          onStart={() => {
            props.controls.start(props.enemy.champion, 0, props.enemy.spells[0].realCooldownSec);
          }}
          onMinusTen={() => {
            props.controls.adjust(props.enemy.champion, 0, -10);
          }}
          onReset={() => {
            props.controls.reset(props.enemy.champion, 0);
          }}
        />
        <SpellButton
          spell={props.enemy.spells[1]}
          remainingSec={props.controls.remainingFor(props.enemy.champion, 1)}
          onStart={() => {
            props.controls.start(props.enemy.champion, 1, props.enemy.spells[1].realCooldownSec);
          }}
          onMinusTen={() => {
            props.controls.adjust(props.enemy.champion, 1, -10);
          }}
          onReset={() => {
            props.controls.reset(props.enemy.champion, 1);
          }}
        />
      </div>
    </div>
  );
}

export function SummonersWidget(props: SummonersWidgetProps): JSX.Element {
  const controls = useSummonerTimers(
    () => props.game,
    () => {
      props.onQuickAction();
    },
  );
  const enemies = (): readonly EnemySummonerCooldowns[] => props.decision?.enemySummoners ?? [];

  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex items-center justify-between gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
          Summoners ennemis
        </span>
        <span class="text-[10px] text-base-content/55">Clic G: start • Clic D: reset</span>
      </div>
      <div class="mt-2 space-y-2">
        <For each={enemies()}>
          {(enemy) => <EnemySummonerRow enemy={enemy} controls={controls} />}
        </For>
      </div>
    </section>
  );
}
