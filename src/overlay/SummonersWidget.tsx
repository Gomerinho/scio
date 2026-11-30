import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";

import { formatCooldown } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, itemIconUrl, summonerIconByName } from "../shared/icons";
import { runeIconUrl } from "../shared/runes";
import type {
  EnemySummonerCooldowns,
  InGameState,
  MatchDecision,
  SummonerSpellCooldown,
} from "../shared/types";
import { HoverPanel } from "./HoverPanel";

const TICK_SLACK_MS = 20;

interface SummonersWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly expanded: boolean;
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
    void nowMs();
    const now = Date.now();
    const untilNextSecond = Object.values(timers())
      .filter((entry) => entry.expiresAtMs > now)
      .map((entry) => (entry.expiresAtMs - now) % 1000 || 1000);
    if (untilNextSecond.length === 0) {
      return;
    }
    const id = window.setTimeout(() => {
      const tickAt = Date.now();
      setNowMs(tickAt);
      setTimers((prev) => pruneExpiredTimers(prev, tickAt));
    }, Math.min(...untilNextSecond) + TICK_SLACK_MS);
    onCleanup(() => {
      window.clearTimeout(id);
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
  readonly onAdjust: (deltaSec: number) => void;
  readonly onReset: () => void;
}): JSX.Element {
  const running = (): boolean => props.remainingSec > 0;
  const sweep = (): string =>
    `${String(Math.min(100, (props.remainingSec / Math.max(1, props.spell.realCooldownSec)) * 100))}%`;

  return (
    <button
      type="button"
      class="relative flex shrink-0 overflow-hidden rounded-[3px] ring-1"
      classList={{ "ring-error/80": running(), "ring-frame hover:ring-accent": !running() }}
      onClick={() => {
        if (running()) {
          props.onReset();
        } else {
          props.onStart();
        }
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        props.onReset();
      }}
      onWheel={(event) => {
        if (running()) {
          event.preventDefault();
          props.onAdjust(event.deltaY > 0 ? -10 : 10);
        }
      }}
    >
      <GameIcon src={summonerIconByName(props.spell.name)} label={props.spell.name} size={24} class={running() ? "grayscale" : ""} />
      <Show when={running()}>
        <span class="scio-cooldown absolute inset-0" style={{ "--cd": sweep() }} />
        <span class="absolute inset-0 flex items-center justify-center text-[10px] font-bold text-white tabular-nums [text-shadow:0_1px_2px_#000]">
          {formatCooldown(props.remainingSec)}
        </span>
      </Show>
    </button>
  );
}

function HasteMarkers(props: { readonly enemy: EnemySummonerCooldowns }): JSX.Element {
  const title = (): string => `Hâte d'invocateur +${String(props.enemy.totalSummonerHaste)}`;
  return (
    <Show when={props.enemy.hasLucidityBoots || props.enemy.hasCosmicInsight}>
      <div class="flex flex-col gap-0.5" title={title()}>
        <Show when={props.enemy.hasLucidityBoots}>
          <GameIcon src={itemIconUrl(3158)} label="Bottes de lucidité" size={11} />
        </Show>
        <Show when={props.enemy.hasCosmicInsight}>
          <GameIcon src={runeIconUrl(8347)} label="Savoir cosmique" size={11} round />
        </Show>
      </div>
    </Show>
  );
}

function SpellSlot(props: {
  readonly enemy: EnemySummonerCooldowns;
  readonly index: 0 | 1;
  readonly controls: TimerControls;
}): JSX.Element {
  const spell = (): SummonerSpellCooldown => props.enemy.spells[props.index];
  return (
    <SpellButton
      spell={spell()}
      remainingSec={props.controls.remainingFor(props.enemy.champion, props.index)}
      onStart={() => { props.controls.start(props.enemy.champion, props.index, spell().realCooldownSec); }}
      onAdjust={(delta) => { props.controls.adjust(props.enemy.champion, props.index, delta); }}
      onReset={() => { props.controls.reset(props.enemy.champion, props.index); }}
    />
  );
}

function EnemySummonerRow(props: {
  readonly enemy: EnemySummonerCooldowns;
  readonly controls: TimerControls;
}): JSX.Element {
  return (
    <div class="flex items-center gap-1">
      <GameIcon src={championIconUrl(props.enemy.champion)} label={props.enemy.champion} size={24} round title={props.enemy.champion} />
      <SpellSlot enemy={props.enemy} index={0} controls={props.controls} />
      <SpellSlot enemy={props.enemy} index={1} controls={props.controls} />
      <HasteMarkers enemy={props.enemy} />
    </div>
  );
}

function SummonerDetails(props: { readonly enemies: readonly EnemySummonerCooldowns[] }): JSX.Element {
  return (
    <HoverPanel
      class="pointer-events-none w-max text-[10px] leading-snug tabular-nums"
      renderBody={() => (
        <>
          <For each={props.enemies}>
            {(enemy) => (
              <p>
                <span class="font-semibold">{enemy.champion}</span>
                <span class="text-base-content/70">
                  {" "}
                  — {enemy.spells.map((spell) => `${spell.name} ${formatCooldown(spell.realCooldownSec)}`).join(" · ")}
                  <Show when={enemy.totalSummonerHaste > 0}> · hâte +{enemy.totalSummonerHaste}</Show>
                </span>
              </p>
            )}
          </For>
          <p class="text-muted">Clic : lancer / annuler · Interactif : clic droit annuler, molette ±10 s</p>
        </>
      )}
    />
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
    <section class="scio-surface relative w-max space-y-1 rounded-box px-2 py-1.5">
      <For each={enemies()}>
        {(enemy) => <EnemySummonerRow enemy={enemy} controls={controls} />}
      </For>
      <Show when={props.expanded && enemies().length > 0}>
        <SummonerDetails enemies={enemies()} />
      </Show>
    </section>
  );
}
