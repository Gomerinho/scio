import { For, Show, type JSX } from "solid-js";

import { formatGold, formatPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Gold } from "../shared/Gold";
import { championIconUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type {
  EnemySpike, EnemySpikeAlert, EnemySpikeEffect, EnemyThreatProfile,
  EnemyThreatSummary, InGameState, MatchDecision, PlayerGoldBreakdown,
} from "../shared/types";
import { HoverPanel } from "./OverlayLayoutChrome";

const SPIKE_EFFECT_LABELS: Record<EnemySpikeEffect, string> = { legendary: "", stasis: "Stase", cleanse: "Purge", antiHeal: "Anti-soin" };

const damageTitle = (threat: EnemyThreatProfile): string =>
  `Dégâts ennemis : ${formatPercent(threat.magicShare)} AP, ${formatPercent(threat.physicalShare)} AD, ${formatPercent(threat.trueShare)} brut`;

const threatTags = (threat: EnemyThreatProfile, primary: EnemyThreatSummary): readonly string[] =>
  [...new Set([...primary.tags, ...threat.alerts])].slice(0, 2);

const width = (share: number): string => `${String(Math.round(share * 100))}%`;

function DamageBar(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="flex h-1 gap-px overflow-hidden rounded-full bg-base-content/10" title={damageTitle(props.threat)}>
      <div class="rounded-full bg-info transition-[width] duration-500" style={{ width: width(props.threat.magicShare) }} />
      <div class="rounded-full bg-warning transition-[width] duration-500" style={{ width: width(props.threat.physicalShare) }} />
      <div class="rounded-full bg-base-content/80 transition-[width] duration-500" style={{ width: width(props.threat.trueShare) }} />
    </div>
  );
}

function ThreatLine(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  const isAp = (): boolean => props.threat.magicShare >= props.threat.physicalShare;
  const share = (): string => formatPercent(isAp() ? props.threat.magicShare : props.threat.physicalShare);
  return (
    <Show when={props.threat.primaryThreat} fallback={<div class="mt-3"><DamageBar threat={props.threat} /></div>}>
      {(primary) => (
        <div class="mt-3 flex items-center gap-2" title={`Menace n°1 : ${primary().champion} (niv. ${String(primary().level)})`}>
          <GameIcon src={championIconUrl(primary().champion)} label={primary().champion} size={24} round class="ring-[1.5px] ring-error" />
          <div class="min-w-0 flex-1 space-y-1">
            <div class="flex items-baseline gap-2 text-[12px] leading-none">
              <For each={threatTags(props.threat, primary())}>
                {(tag, idx) => <span class="truncate" classList={{ "font-semibold": idx() === 0, "text-muted": idx() > 0 }}>{tag}</span>}
              </For>
              <span class="ml-auto shrink-0 text-[10px] font-semibold tabular-nums" classList={{ "text-info": isAp(), "text-warning": !isAp() }}>
                {share()} {isAp() ? "AP" : "AD"}
              </span>
            </div>
            <DamageBar threat={props.threat} />
          </div>
        </div>
      )}
    </Show>
  );
}

function SpikeLabel(props: { readonly spike: EnemySpike }): JSX.Element {
  return (
    <Show
      when={props.spike.kind === "item" ? props.spike : null}
      fallback={<span class="font-semibold">Niv. {props.spike.kind === "level" ? props.spike.level : 0}</span>}
    >
      {(item) => (
        <>
          <ItemIcon id={item().itemId} name={item().name} size={20} class="ring-1 ring-frame" />
          <span class="font-semibold">{item().name}</span>
          <Show when={SPIKE_EFFECT_LABELS[item().effect]}>{(label) => <span class="text-muted">{label()}</span>}</Show>
        </>
      )}
    </Show>
  );
}

function ExpandedThreat(props: { readonly players: readonly PlayerGoldBreakdown[]; readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="mt-3 space-y-2">
      <div class="flex gap-2">
        <For each={props.players.filter((player) => !player.isAlly)}>
          {(enemy) => (
            <div class="flex flex-col items-center gap-1" title={`${enemy.champion} — ${formatGold(enemy.equippedGold)} équipé`}>
              <div class="relative">
                <GameIcon src={championIconUrl(enemy.champion)} label={enemy.champion} size={20} round />
                <Show when={enemy.unspentAlert}><span class="absolute -top-0.5 -right-0.5 h-1.5 w-1.5 rounded-full bg-gold" /></Show>
              </div>
              <Gold amount={enemy.equippedGold} role="price" tone="text-base-content/70" class="text-[10px] leading-none" />
            </div>
          )}
        </For>
      </div>
      <div class="space-y-1 text-[10px] leading-snug">
        <Show when={props.threat.primaryThreat}>
          {(p) => (
            <p class="flex flex-wrap items-baseline gap-x-2 tabular-nums text-muted">
              <span class="font-semibold text-base-content">{p().champion}</span>
              <span>Niv. {p().level}</span>
              <span>{p().kills}/{p().deaths}/{p().assists}</span>
              <Gold amount={p().equippedGold} role="price" />
            </p>
          )}
        </Show>
        <p class="flex gap-2 tabular-nums">
          <span class="text-info">{formatPercent(props.threat.magicShare)} AP</span>
          <span class="text-warning">{formatPercent(props.threat.physicalShare)} AD</span>
          <span class="text-base-content/80">{formatPercent(props.threat.trueShare)} brut</span>
        </p>
        <Show when={props.threat.alerts.length > 0}>
          <p class="flex flex-wrap gap-x-2 text-base-content/80"><For each={props.threat.alerts}>{(alert) => <span>{alert}</span>}</For></p>
        </Show>
      </div>
    </div>
  );
}

export function GoldThreatWidget(props: { readonly game: InGameState; readonly decision: MatchDecision | null; readonly expanded: boolean }): JSX.Element {
  const teamDiff = (): number => props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff;
  return (
    <section class="scio-surface relative w-max min-w-48 max-w-60 rounded-box p-2">
      <div class="flex items-baseline gap-4">
        <div class="flex items-baseline gap-1" title="Écart d'or équipé entre les équipes">
          <span class="scio-label">Équipe</span>
          <Gold amount={teamDiff()} role="diff" class="text-[16px] leading-none font-semibold" />
        </div>
        <Show when={props.decision?.gold.laneDiff}>
          {(lane) => (
            <div class="ml-auto flex items-center gap-1 self-center" title={`Écart d'or avec ${lane().opponentChampion}`}>
              <GameIcon src={championIconUrl(lane().opponentChampion)} label={lane().opponentChampion} size={16} round class="ring-1 ring-frame" />
              <Gold amount={lane().diff} role="diff" class="text-[12px] leading-none font-semibold" />
            </div>
          )}
        </Show>
      </div>
      <Show when={props.decision?.threat}>{(threat) => <ThreatLine threat={threat()} />}</Show>
      <Show when={props.game.spikeAlerts.length > 0}>
        <HoverPanel
          class="pointer-events-none mt-1 w-max space-y-1"
          renderBody={() => (
            <For each={props.game.spikeAlerts}>
              {(alert: EnemySpikeAlert) => (
                <div class="flex items-center gap-2 text-[12px]">
                  <GameIcon src={championIconUrl(alert.champion)} label={alert.champion} size={20} round class="ring-[1.5px] ring-error" />
                  <SpikeLabel spike={alert.spike} />
                </div>
              )}
            </For>
          )}
        />
      </Show>
      <Show when={props.expanded ? props.decision : null}>
        {(decision) => <ExpandedThreat players={decision().gold.players} threat={decision().threat} />}
      </Show>
    </section>
  );
}
