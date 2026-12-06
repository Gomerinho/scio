import { For, Show, type JSX } from "solid-js";

import { formatGold, formatGoldCompact, formatGoldShort, formatPercent, goldDiffTone } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { championIconUrl } from "../shared/icons";
import type { EnemySpike, EnemySpikeAlert, EnemySpikeEffect } from "../shared/tempo-types";
import type {
  EnemyThreatProfile,
  EnemyThreatSummary,
  InGameState,
  MatchDecision,
  PlayerGoldBreakdown,
} from "../shared/types";

import { HoverPanel } from "./HoverPanel";

interface GoldThreatWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly expanded: boolean;
}

function damageTitle(threat: EnemyThreatProfile): string {
  return `Dégâts ennemis : ${formatPercent(threat.magicShare)} AP • ${formatPercent(threat.physicalShare)} AD • ${formatPercent(threat.trueShare)} brut`;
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
  const share = (): string => formatPercent(isAp() ? props.threat.magicShare : props.threat.physicalShare);

  return (
    <span
      class="ml-auto shrink-0 text-[10px] font-bold tabular-nums"
      classList={{ "text-info": isAp(), "text-warning": !isAp() }}
      title={damageTitle(props.threat)}
    >
      {isAp() ? "AP" : "AD"} {share()}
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
            <span class="text-[9px] tabular-nums text-base-content/70">{formatGoldCompact(enemy.equippedGold)}</span>
          </div>
        )}
      </For>
    </div>
  );
}

const SPIKE_EFFECT_LABELS: Record<EnemySpikeEffect, string> = {
  legendary: "",
  stasis: "Stase",
  cleanse: "Purge",
  antiHeal: "Anti-soin",
};

function SpikeLabel(props: { readonly spike: EnemySpike }): JSX.Element {
  return (
    <Show
      when={props.spike.kind === "item" ? props.spike : null}
      fallback={<span class="font-semibold">Niv. {props.spike.kind === "level" ? props.spike.level : 0}</span>}
    >
      {(item) => (
        <>
          <ItemIcon id={item().itemId} name={item().name} size={16} class="ring-1 ring-frame" />
          <span class="font-semibold">{item().name}</span>
          <span class="text-warning">{SPIKE_EFFECT_LABELS[item().effect]}</span>
        </>
      )}
    </Show>
  );
}

function SpikeAlerts(props: { readonly alerts: readonly EnemySpikeAlert[] }): JSX.Element {
  return (
    <HoverPanel
      class="pointer-events-none w-max"
      renderBody={() => (
        <For each={props.alerts}>
          {(alert) => (
            <div class="flex items-center gap-1.5 text-[11px]">
              <GameIcon src={championIconUrl(alert.champion)} label={alert.champion} size={18} round class="ring-[1.5px] ring-error" />
              <SpikeLabel spike={alert.spike} />
            </div>
          )}
        </For>
      )}
    />
  );
}

function ThreatDetails(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="text-[10px] leading-snug text-base-content/70">
      <Show when={props.threat.primaryThreat}>
        {(primary) => (
          <p>
            {primary().champion} · niv. {primary().level} · {primary().kills}/{primary().deaths}/{primary().assists} · {formatGold(primary().equippedGold)}
          </p>
        )}
      </Show>
      <p>{damageTitle(props.threat)}</p>
      <Show when={props.threat.alerts.length > 0}>
        <p class="text-warning">{props.threat.alerts.join(" · ")}</p>
      </Show>
    </div>
  );
}

export function GoldThreatWidget(props: GoldThreatWidgetProps): JSX.Element {
  const teamDiff = (): number => props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff;

  return (
    <section class="scio-surface relative w-max max-w-60 space-y-1 rounded-box px-2 pt-1 pb-1.5">
      <div class="flex items-center gap-3">
        <div class="flex items-baseline gap-1" title="Écart d'or équipé entre les équipes">
          <span class="text-[9px] font-semibold uppercase tracking-wider text-muted">Éq.</span>
          <span class={`text-[15px] font-bold tabular-nums ${goldDiffTone(teamDiff())}`}>{formatGoldShort(teamDiff())}</span>
        </div>
        <Show when={props.decision?.gold.laneDiff}>
          {(lane) => (
            <div class="ml-auto flex items-center gap-1" title={`Écart d'or avec ${lane().opponentChampion}`}>
              <GameIcon src={championIconUrl(lane().opponentChampion)} label={lane().opponentChampion} size={16} round />
              <span class={`text-[13px] font-bold tabular-nums ${goldDiffTone(lane().diff)}`}>{formatGoldShort(lane().diff)}</span>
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
      <Show when={props.game.spikeAlerts.length > 0}>
        <SpikeAlerts alerts={props.game.spikeAlerts} />
      </Show>
      <Show when={props.expanded ? props.decision : null}>
        {(decision) => (
          <>
            <EnemyGoldRow players={decision().gold.players} />
            <ThreatDetails threat={decision().threat} />
          </>
        )}
      </Show>
    </section>
  );
}
