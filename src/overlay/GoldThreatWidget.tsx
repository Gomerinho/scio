import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGold, formatGoldShort } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type {
  EnemyThreatProfile,
  EnemyThreatSummary,
  InGameState,
  MatchDecision,
  PlayerGoldBreakdown,
} from "../shared/types";

interface GoldThreatWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly interactive: boolean;
}

function diffClass(diff: number): string {
  if (diff > 0) {
    return "text-success";
  }
  return diff < 0 ? "text-error" : "text-base-content";
}

function pct(ratio: number): string {
  return `${String(Math.round(ratio * 100))}%`;
}

function damageTitle(threat: EnemyThreatProfile): string {
  return `Dégâts ennemis : ${pct(threat.magicShare)} AP • ${pct(threat.physicalShare)} AD • ${pct(threat.trueShare)} brut`;
}

function DamageEdge(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  const ap = (): number => Math.round(props.threat.magicShare * 100);
  const ad = (): number => Math.round(props.threat.physicalShare * 100);

  return (
    <div class="absolute inset-x-0 bottom-0 flex h-[3px] overflow-hidden rounded-b-box" title={damageTitle(props.threat)}>
      <div class="bg-info" style={{ width: `${String(ap())}%` }} />
      <div class="bg-warning" style={{ width: `${String(ad())}%` }} />
      <div class="flex-1 bg-base-content/70" />
    </div>
  );
}

function DominantDamage(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  const isAp = (): boolean => props.threat.magicShare >= props.threat.physicalShare;
  const share = (): number => Math.round((isAp() ? props.threat.magicShare : props.threat.physicalShare) * 100);

  return (
    <span
      class="ml-auto shrink-0 text-[10px] font-bold tabular-nums"
      classList={{ "text-info": isAp(), "text-warning": !isAp() }}
      title={damageTitle(props.threat)}
    >
      {isAp() ? "AP" : "AD"} {share()}%
    </span>
  );
}

function threatTags(threat: EnemyThreatProfile, primary: EnemyThreatSummary): string {
  return [...new Set([...primary.tags, ...threat.alerts])].slice(0, 2).join(" · ");
}

function ThreatLine(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <Show when={props.threat.primaryThreat}>
      {(primary) => (
        <div class="flex items-center gap-1.5" title={`Menace n°1 : ${primary().champion} (niv. ${String(primary().level)})`}>
          <GameIcon src={championIconUrl(primary().champion)} label={primary().champion} size={20} round class="ring-[1.5px] ring-error" />
          <span class="truncate text-[11px] font-semibold text-error">{threatTags(props.threat, primary())}</span>
          <DominantDamage threat={props.threat} />
        </div>
      )}
    </Show>
  );
}

function EnemyGoldRow(props: { readonly players: readonly PlayerGoldBreakdown[] }): JSX.Element {
  const enemies = (): readonly PlayerGoldBreakdown[] => props.players.filter((player) => !player.isAlly);

  return (
    <div class="flex gap-1.5 border-t border-line pt-1.5">
      <For each={enemies()}>
        {(enemy) => (
          <div class="flex flex-col items-center" title={`${enemy.champion} — ${formatGold(enemy.equippedGold)} équipé`}>
            <div class="relative">
              <GameIcon src={championIconUrl(enemy.champion)} label={enemy.champion} size={20} round />
              <Show when={enemy.unspentAlert}>
                <span class="absolute -top-0.5 -right-0.5 h-1.5 w-1.5 rounded-full bg-gold" />
              </Show>
            </div>
            <span class="text-[9px] tabular-nums text-base-content/70">{formatGoldShort(enemy.equippedGold).replace("+", "")}</span>
          </div>
        )}
      </For>
    </div>
  );
}

export function GoldThreatWidget(props: GoldThreatWidgetProps): JSX.Element {
  const [hovered, setHovered] = createSignal(false);
  const teamDiff = (): number => props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff;

  return (
    <section
      class="scio-surface relative w-max max-w-60 space-y-1 rounded-box px-2 pt-1 pb-1.5"
      onMouseEnter={() => { setHovered(true); }}
      onMouseLeave={() => { setHovered(false); }}
    >
      <div class="flex items-center gap-3">
        <div class="flex items-baseline gap-1" title="Écart d'or équipé entre les équipes">
          <span class="text-[9px] font-semibold uppercase tracking-wider text-muted">Éq.</span>
          <span class={`text-[15px] font-bold tabular-nums ${diffClass(teamDiff())}`}>{formatGoldShort(teamDiff())}</span>
        </div>
        <Show when={props.decision?.gold.laneDiff}>
          {(lane) => (
            <div class="ml-auto flex items-center gap-1" title={`Écart d'or avec ${lane().opponentChampion}`}>
              <GameIcon src={championIconUrl(lane().opponentChampion)} label={lane().opponentChampion} size={16} round />
              <span class={`text-[13px] font-bold tabular-nums ${diffClass(lane().diff)}`}>{formatGoldShort(lane().diff)}</span>
            </div>
          )}
        </Show>
      </div>
      <Show when={props.decision?.threat}>
        {(threat) => (
          <>
            <ThreatLine threat={threat()} />
            <DamageEdge threat={threat()} />
          </>
        )}
      </Show>
      <Show when={(props.interactive || hovered()) && props.decision !== null}>
        <EnemyGoldRow players={props.decision?.gold.players ?? []} />
      </Show>
    </section>
  );
}
