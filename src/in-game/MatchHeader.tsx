import { For, Show, type JSX } from "solid-js";

import { formatCooldown, formatGameTime, formatGold, formatGoldShort, formatPercent, goldDiffTone } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, objectiveIconUrl } from "../shared/icons";
import type {
  InGameState,
  LaneGoldDiff,
  MatchDecision,
  MatchEventsSummary,
  ObjectiveTimerSnapshot,
  PlayerSnapshot,
} from "../shared/types";
import { kdaRatio, perMinute, splitTeams } from "./teams";

function StatusPill(props: { readonly game: InGameState; readonly player: PlayerSnapshot }): JSX.Element {
  return (
    <>
      <Show when={props.game.isDead}>
        <span class="rounded-full bg-error/15 px-2 text-[11px] font-semibold text-error tabular-nums">
          Mort · retour dans {formatCooldown(props.player.respawnTimerSec)}
        </span>
      </Show>
      <Show when={!props.game.isDead && props.game.atFountain}>
        <span class="rounded-full bg-gold/15 px-2 text-[11px] font-semibold text-gold">À la fontaine</span>
      </Show>
    </>
  );
}

function PlayerSummary(props: {
  readonly game: InGameState;
  readonly player: PlayerSnapshot;
  readonly allyKills: number;
}): JSX.Element {
  const participation = (): string | null =>
    props.allyKills > 0
      ? `${formatPercent((props.player.kills + props.player.assists) / props.allyKills)} participation`
      : null;

  return (
    <div class="flex min-w-0 items-center gap-3">
      <div class="relative">
        <GameIcon src={championIconUrl(props.player.champion)} label={props.player.champion} size={56} class="ring-1 ring-frame" />
        <span class="absolute -right-1 -bottom-1 rounded-sm bg-base-300 px-1 text-[11px] font-bold tabular-nums ring-1 ring-line">
          {props.player.level}
        </span>
      </div>
      <div class="min-w-0 space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <span class="text-lg font-semibold">{props.player.champion}</span>
          <StatusPill game={props.game} player={props.player} />
        </div>
        <div class="flex flex-wrap gap-x-4 gap-y-0.5 text-xs text-base-content/70 tabular-nums">
          <span>
            <span class="font-semibold text-base-content">
              {props.player.kills}/{props.player.deaths}/{props.player.assists}
            </span>{" "}
            KDA {kdaRatio(props.player)}
          </span>
          <span>{props.player.creepScore} CS · {perMinute(props.player.creepScore, props.game.gameTimeSec)}/min</span>
          <Show when={participation()}>{(label) => <span>{label()}</span>}</Show>
          <span class="font-semibold text-gold">{formatGold(props.game.currentGold)} en poche</span>
        </div>
      </div>
    </div>
  );
}

function Scoreline(props: { readonly game: InGameState }): JSX.Element {
  return (
    <div class="flex flex-col items-center px-2">
      <span class="text-xs font-semibold text-muted tabular-nums">{formatGameTime(props.game.gameTimeSec)}</span>
      <div class="font-display text-3xl font-bold tabular-nums">
        <span class="text-info">{props.game.eventsSummary.allyKills}</span>
        <span class="mx-2 text-muted">–</span>
        <span class="text-error">{props.game.eventsSummary.enemyKills}</span>
      </div>
    </div>
  );
}

function teamStats(ev: MatchEventsSummary, rift: boolean): readonly (readonly [string, string])[] {
  const stats: (readonly [string, string])[] = [
    ["Tours", `${String(ev.allyTurretsDestroyed)} – ${String(ev.enemyTurretsDestroyed)}`],
  ];
  if (rift) {
    stats.push(
      ["Dragons", `${String(ev.allyDragons)} – ${String(ev.enemyDragons)}`],
      ["Larves", String(ev.voidgrubsKilled)],
      ["Héraut", ev.heraldKilled ? "Pris" : "—"],
      ["Barons", String(ev.baronsKilled)],
    );
  }
  if (ev.dragonSoul !== null) {
    stats.push(["Âme", ev.dragonSoul]);
  }
  return stats;
}

function GoldDiffs(props: { readonly teamDiff: number; readonly lane: LaneGoldDiff | null }): JSX.Element {
  return (
    <div class="flex gap-5">
      <div class="flex flex-col items-end" title="Écart d'or équipé entre les équipes">
        <span class="scio-label">Or équipe</span>
        <span class={`font-display text-xl font-bold tabular-nums ${goldDiffTone(props.teamDiff)}`}>{formatGoldShort(props.teamDiff)}</span>
      </div>
      <Show when={props.lane}>
        {(lane) => (
          <div class="flex flex-col items-end" title={`${formatGold(lane().localEquippedGold)} contre ${formatGold(lane().opponentEquippedGold)}`}>
            <span class="scio-label">Face à {lane().opponentChampion}</span>
            <span class={`font-display text-xl font-bold tabular-nums ${goldDiffTone(lane().diff)}`}>{formatGoldShort(lane().diff)}</span>
          </div>
        )}
      </Show>
    </div>
  );
}

function objectiveTone(seconds: number): string {
  if (seconds === 0) {
    return "text-success";
  }
  if (seconds <= 30) {
    return "text-warning";
  }
  return seconds <= 60 ? "text-info" : "text-base-content/80";
}

function ObjectiveTimers(props: { readonly objectives: readonly ObjectiveTimerSnapshot[] }): JSX.Element {
  return (
    <For each={props.objectives}>
      {(objective) => (
        <div class="flex items-center gap-1.5" title={objective.status}>
          <img src={objectiveIconUrl(objective.name)} alt="" draggable={false} class="h-5 w-5" />
          <span class="text-xs text-base-content/70">{objective.name}</span>
          <span class={`text-xs font-bold tabular-nums ${objectiveTone(objective.secondsUntilSpawn)}`}>
            {objective.secondsUntilSpawn === 0 ? "En vie" : formatCooldown(objective.secondsUntilSpawn)}
          </span>
        </div>
      )}
    </For>
  );
}

export function MatchHeader(props: { readonly game: InGameState; readonly decision: MatchDecision | null }): JSX.Element {
  const local = (): PlayerSnapshot | null => splitTeams(props.game.players).local;
  const ev = (): MatchEventsSummary => props.game.eventsSummary;

  return (
    <section class="scio-panel">
      <div class="flex flex-wrap items-center gap-x-8 gap-y-4 px-4 py-3">
        <Show when={local()}>
          {(player) => <PlayerSummary game={props.game} player={player()} allyKills={ev().allyKills} />}
        </Show>
        <Scoreline game={props.game} />
        <div class="ml-auto">
          <GoldDiffs teamDiff={props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff} lane={props.decision?.gold.laneDiff ?? null} />
        </div>
      </div>
      <div class="flex flex-wrap items-center gap-x-5 gap-y-2 border-t border-line px-4 py-2 text-xs">
        <For each={teamStats(ev(), props.game.aramModifiers === null)}>
          {([label, value]) => (
            <span class="text-muted">
              {label} <span class="font-semibold text-base-content tabular-nums">{value}</span>
            </span>
          )}
        </For>
        <Show when={props.game.objectives.length > 0}>
          <span class="h-4 w-px bg-line" />
          <ObjectiveTimers objectives={props.game.objectives} />
        </Show>
        <Show when={ev().lastEvent}>
          {(last) => <span class="ml-auto truncate text-base-content/55">{last()}</span>}
        </Show>
      </div>
    </section>
  );
}
