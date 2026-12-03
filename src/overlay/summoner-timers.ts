import { createEffect, createSignal, onCleanup } from "solid-js";

import type { FocusCue } from "../shared/decision-types";
export type { FocusCue };
import { t } from "../shared/i18n";
import { formatGameTime } from "../shared/format";
import { roleKey } from "../shared/icons";
import { summonerSpellKeyByName } from "../shared/runes";
import type { EnemySummonerCooldowns, InGameState, PoolRoleKey } from "../shared/types";
import { FOCUS_HOLD_SEC } from "./adaptive-hud";

const TICK_SLACK_MS = 20;
const ROLE_ORDER: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];
const ROLE_LABEL: Readonly<Record<PoolRoleKey, string>> = {
  top: "TOP",
  jungle: "JGL",
  mid: "MID",
  bottom: "ADC",
  support: "SUP",
};
const SPELL_LETTER: Readonly<Record<string, string>> = {
  SummonerFlash: "F",
  SummonerTeleport: "TP",
  SummonerDot: "IGN",
  SummonerHeal: "HEAL",
  SummonerBarrier: "BAR",
  SummonerExhaust: "EXH",
  SummonerBoost: "CLE",
  SummonerHaste: "GHO",
  SummonerSmite: "SMI",
  SummonerSnowball: "MARK",
  SummonerMana: "CLA",
};

export const FLASH_REMINDER_SEC = 15;

interface ActiveSpellTimer {
  readonly expiresAtMs: number;
  readonly totalSec: number;
}

export interface TimerControls {
  readonly remainingFor: (champion: string, index: number) => number;
  readonly start: (champion: string, index: number, cdSec: number) => void;
  readonly adjust: (champion: string, index: number, deltaSec: number) => void;
  readonly reset: (champion: string, index: number) => void;
}

export function isFlashSpell(name: string): boolean {
  return summonerSpellKeyByName(name) === "SummonerFlash";
}

export function flashTarget(
  enemies: readonly EnemySummonerCooldowns[],
  roleIndex: number,
): { readonly champion: string; readonly index: 0 | 1; readonly cooldownSec: number } | null {
  const role = ROLE_ORDER[roleIndex];
  const enemy = role === undefined ? undefined : enemies.find((entry) => roleKey(entry.role) === role);
  if (enemy === undefined) {
    return null;
  }
  const index = isFlashSpell(enemy.spells[0].name) ? 0 : 1;
  const spell = enemy.spells[index];
  return isFlashSpell(spell.name)
    ? { champion: enemy.champion, index, cooldownSec: spell.realCooldownSec }
    : null;
}

function roleRank(enemy: EnemySummonerCooldowns): number {
  const role = roleKey(enemy.role);
  return role === null ? ROLE_ORDER.length : ROLE_ORDER.indexOf(role);
}

function spellLetter(name: string): string {
  const key = summonerSpellKeyByName(name);
  return (key === null ? undefined : SPELL_LETTER[key]) ?? name.slice(0, 3).toUpperCase();
}

export function copyTimersText(
  enemies: readonly EnemySummonerCooldowns[],
  remainingFor: (champion: string, index: number) => number,
  gameTimeSec: number,
): string {
  return [...ROLE_ORDER.keys(), ROLE_ORDER.length]
    .flatMap((rank) => enemies.filter((enemy) => roleRank(enemy) === rank))
    .flatMap((enemy) => {
      const role = roleKey(enemy.role);
      const label = role === null ? enemy.champion : ROLE_LABEL[role];
      return enemy.spells.flatMap((spell, index) => {
        const remaining = remainingFor(enemy.champion, index);
        return remaining > 0
          ? [`${label} ${spellLetter(spell.name)} ${formatGameTime(gameTimeSec + remaining)}`]
          : [];
      });
    })
    .join(" | ");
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

export function useSummonerTimers(getGame: () => InGameState): TimerControls {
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

export function copyButtonLabel(copied: boolean): string {
  return t(copied ? "Copié" : "Copier timers");
}

const FLASH_ROLE_TITLE: Readonly<Record<PoolRoleKey, string>> = {
  top: "Top",
  jungle: "Jungle",
  mid: "Mid",
  bottom: "ADC",
  support: "Sup",
};

export function soonestFlashCue(
  enemies: readonly EnemySummonerCooldowns[],
  remainingFor: (champion: string, index: number) => number,
  gameTimeSec: number,
): FocusCue | null {
  let best: { readonly role: string; readonly remaining: number } | null = null;
  for (const enemy of enemies) {
    for (const index of [0, 1] as const) {
      if (!isFlashSpell(enemy.spells[index].name)) {
        continue;
      }
      const remaining = remainingFor(enemy.champion, index);
      if (remaining > 0 && remaining <= FLASH_REMINDER_SEC && (best === null || remaining < best.remaining)) {
        const key = roleKey(enemy.role);
        best = { role: key === null ? enemy.champion : FLASH_ROLE_TITLE[key], remaining };
      }
    }
  }
  if (best === null) {
    return null;
  }
  return {
    widget: "summoners",
    priority: "other",
    textKey: "focus.flashSoon",
    args: { role: best.role, seconds: String(Math.ceil(best.remaining)) },
    expiresAtSec: gameTimeSec + FOCUS_HOLD_SEC,
  };
}
