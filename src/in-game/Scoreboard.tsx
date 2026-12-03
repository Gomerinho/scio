import { For, Show, type JSX } from "solid-js";

import { formatCooldown, formatGold, formatGoldCompact, formatPercent, formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, itemIconUrl, roleKey, summonerIconByName } from "../shared/icons";
import type {
  EnemySummonerCooldowns,
  InGameState,
  MatchDecision,
  PlayerGoldBreakdown,
  PlayerSnapshot,
} from "../shared/types";
import { PanelHeader } from "./Panel";
import { kdaRatio, perMinute, splitTeams } from "./teams";

const ROW_GRID = "grid grid-cols-[minmax(8rem,1fr)_4rem_4.5rem_4.5rem_9.5rem_4rem] items-center gap-2 px-3";

interface RowContext {
  readonly gameTimeSec: number;
  readonly decision: MatchDecision | null;
  readonly laneOpponent: string | null;
}

function threatShare(ctx: RowContext, champion: string): number | null {
  return ctx.decision?.threat.enemies.find((enemy) => enemy.champion === champion)?.threatWeight ?? null;
}

function cooldownsOf(ctx: RowContext, champion: string): EnemySummonerCooldowns | undefined {
  return ctx.decision?.enemySummoners.find((entry) => entry.champion === champion);
}

function goldOf(ctx: RowContext, champion: string): PlayerGoldBreakdown | undefined {
  return ctx.decision?.gold.players.find((entry) => entry.champion === champion);
}

function roleLabel(role: string): string {
  const key = roleKey(role);
  return key === null ? "" : formatRoleLabel(key);
}

function ChampionCell(props: { readonly player: PlayerSnapshot; readonly share: number | null }): JSX.Element {
  return (
    <div class="flex min-w-0 items-center gap-2.5">
      <div class="relative shrink-0">
        <GameIcon
          src={championIconUrl(props.player.champion)}
          label={props.player.champion}
          size={30}
          class={props.player.isDead ? "opacity-40 grayscale" : ""}
        />
        <Show when={props.player.isDead}>
          <span class="absolute inset-0 flex items-center justify-center text-xs font-bold text-error tabular-nums">
            {Math.ceil(props.player.respawnTimerSec)}
          </span>
        </Show>
        <span class="absolute -right-1 -bottom-1 rounded-sm bg-base-300 px-0.5 text-[9px] font-bold tabular-nums ring-1 ring-line">
          {props.player.level}
        </span>
      </div>
      <div class="min-w-0">
        <div class="truncate text-[13px] leading-4 font-semibold">{props.player.champion}</div>
        <div class="flex gap-x-2 text-[11px] leading-[14px] whitespace-nowrap text-muted">
          <span>{roleLabel(props.player.role)}</span>
          <Show when={props.share}>
            {(share) => <span class="font-semibold text-error/90" title="Part de la menace ennemie totale">Menace {formatPercent(share())}</span>}
          </Show>
        </div>
      </div>
    </div>
  );
}

function spellTitle(name: string, cooldowns: EnemySummonerCooldowns | undefined, index: number): string {
  const spell = cooldowns?.spells[index];
  if (spell === undefined) {
    return name;
  }
  const bonus = [cooldowns?.hasLucidityBoots === true ? "Bottes de lucidité" : "", cooldowns?.hasCosmicInsight === true ? "Savoir cosmique" : ""]
    .filter((label) => label.length > 0)
    .join(" + ");
  return `${name} — ${formatCooldown(spell.realCooldownSec)} de recharge${bonus.length > 0 ? ` (${bonus})` : ""}`;
}

function SummonerCell(props: { readonly player: PlayerSnapshot; readonly cooldowns: EnemySummonerCooldowns | undefined }): JSX.Element {
  return (
    <div class="flex gap-1">
      <For each={props.player.summoners}>
        {(name, idx) => (
          <div class="flex flex-col items-center" title={spellTitle(name, props.cooldowns, idx())}>
            <GameIcon src={summonerIconByName(name)} label={name} size={20} />
            <Show when={props.cooldowns?.spells[idx()]}>
              {(spell) => <span class="text-[9px] leading-tight text-muted tabular-nums">{formatCooldown(spell().realCooldownSec)}</span>}
            </Show>
          </div>
        )}
      </For>
    </div>
  );
}

function ItemsCell(props: { readonly player: PlayerSnapshot }): JSX.Element {
  return (
    <div class="flex gap-0.5">
      <For each={props.player.items}>
        {(item) => <GameIcon src={itemIconUrl(item.id)} label={item.name} size={22} title={`${item.name} — ${formatGold(item.totalGold)}`} />}
      </For>
    </div>
  );
}

function GoldCell(props: { readonly player: PlayerSnapshot; readonly gold: PlayerGoldBreakdown | undefined }): JSX.Element {
  return (
    <div class="flex flex-col items-end text-xs tabular-nums">
      <span class="font-semibold" title={`${formatGold(props.player.equippedGold)} équipés`}>
        {formatGoldCompact(props.player.equippedGold)}
      </span>
      <Show when={props.gold?.unspentAlert === true ? props.gold : undefined}>
        {(gold) => (
          <span class="whitespace-nowrap text-[10px] font-semibold text-gold" title="Or probablement non dépensé : gros achat au prochain retour">
            ≈{formatGoldCompact(gold().estimatedUnspentGold)} en poche
          </span>
        )}
      </Show>
    </div>
  );
}

function PlayerRow(props: { readonly player: PlayerSnapshot; readonly ctx: RowContext; readonly enemy: boolean }): JSX.Element {
  return (
    <div
      class={`${ROW_GRID} h-9`}
      classList={{
        "bg-primary/10": props.player.isLocalPlayer,
        "bg-error/10": props.player.champion === props.ctx.laneOpponent,
      }}
    >
      <ChampionCell player={props.player} share={props.enemy ? threatShare(props.ctx, props.player.champion) : null} />
      <SummonerCell player={props.player} cooldowns={props.enemy ? cooldownsOf(props.ctx, props.player.champion) : undefined} />
      <div class="text-xs tabular-nums">
        <div class="leading-4 font-semibold">{props.player.kills}/{props.player.deaths}/{props.player.assists}</div>
        <div class="text-[11px] leading-[14px] text-muted">{kdaRatio(props.player)}</div>
      </div>
      <div class="text-xs tabular-nums">
        <div class="leading-4 font-semibold">{props.player.creepScore}</div>
        <div class="text-[11px] leading-[14px] text-muted">{perMinute(props.player.creepScore, props.ctx.gameTimeSec)}/min</div>
      </div>
      <ItemsCell player={props.player} />
      <GoldCell player={props.player} gold={goldOf(props.ctx, props.player.champion)} />
    </div>
  );
}

function TeamBlock(props: {
  readonly title: string;
  readonly tone: string;
  readonly players: readonly PlayerSnapshot[];
  readonly ctx: RowContext;
  readonly enemy: boolean;
}): JSX.Element {
  const equipped = (): number => props.players.reduce((sum, player) => sum + player.equippedGold, 0);

  return (
    <div>
      <div class={`${ROW_GRID} pt-2 pb-1 scio-label text-[10px]`}>
        <span class={props.tone}>{props.title}</span>
        <span>Sorts</span>
        <span>KDA</span>
        <span>CS</span>
        <span>Items</span>
        <span class="text-right tabular-nums">{formatGoldCompact(equipped())}</span>
      </div>
      <For each={props.players}>{(player) => <PlayerRow player={player} ctx={props.ctx} enemy={props.enemy} />}</For>
    </div>
  );
}

export function Scoreboard(props: { readonly game: InGameState; readonly decision: MatchDecision | null }): JSX.Element {
  const ctx = (): RowContext => ({
    gameTimeSec: props.game.gameTimeSec,
    decision: props.decision,
    laneOpponent: props.decision?.gold.laneDiff?.opponentChampion ?? null,
  });

  return (
    <section class="scio-panel">
      <PanelHeader title="Tableau des scores" aside={() => <span>Survole un sort ou un item pour le détail</span>} />
      <div class="overflow-x-auto">
        <div class="min-w-[36rem] divide-y divide-line">
          <TeamBlock title="Ton équipe" tone="text-info" players={splitTeams(props.game.players).allies} ctx={ctx()} enemy={false} />
          <TeamBlock title="Ennemis" tone="text-error" players={splitTeams(props.game.players).enemies} ctx={ctx()} enemy />
        </div>
      </div>
    </section>
  );
}
