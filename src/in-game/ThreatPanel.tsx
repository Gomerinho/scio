import { For, Show, type JSX } from "solid-js";

import { formatGoldCompact, formatPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type { EnemyThreatProfile, EnemyThreatSummary } from "../shared/types";
import { DamageBar, Meter, PanelHeader } from "./Panel";

const SIGNALS: readonly (readonly [string, (threat: EnemyThreatProfile) => number])[] = [
  ["Burst AD", (threat) => threat.burstAd],
  ["Burst AP", (threat) => threat.burstAp],
  ["DPS critique", (threat) => threat.critDps],
  ["Contrôles durs", (threat) => threat.hardCc],
  ["Suppression", (threat) => threat.suppression],
  ["Poke", (threat) => threat.poke],
  ["Soins", (threat) => threat.healing],
  ["Boucliers", (threat) => threat.shielding],
  ["Tanks PV", (threat) => threat.hpStacking],
  ["Armure ennemie", (threat) => threat.armorStacking],
  ["RM ennemie", (threat) => threat.mrStacking],
];

function signalTone(value: number): string {
  if (value >= 0.7) {
    return "bg-error";
  }
  return value >= 0.45 ? "bg-warning" : "bg-base-content/40";
}

function defenseHint(threat: EnemyThreatProfile): string {
  if (threat.magicShare >= 0.6) {
    return "Dégâts surtout magiques : la résistance magique rapporte le plus.";
  }
  if (threat.physicalShare >= 0.6) {
    return "Dégâts surtout physiques : l'armure rapporte le plus.";
  }
  return "Dégâts mixtes : répartis armure et résistance magique.";
}

function DamageProfile(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <div class="flex gap-4 text-xs font-semibold tabular-nums">
        <span class="text-info">AP {formatPercent(props.threat.magicShare)}</span>
        <span class="text-warning">AD {formatPercent(props.threat.physicalShare)}</span>
        <span class="text-base-content/70">Brut {formatPercent(props.threat.trueShare)}</span>
      </div>
      <DamageBar magic={props.threat.magicShare} physical={props.threat.physicalShare} class="h-2.5" />
      <p class="text-xs text-base-content/65">{defenseHint(props.threat)}</p>
    </div>
  );
}

function Signals(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="grid grid-cols-[7rem_minmax(0,1fr)_2.5rem] items-center gap-x-3 gap-y-1.5 text-xs">
      <For each={SIGNALS}>
        {([label, read]) => (
          <>
            <span class="text-base-content/75">{label}</span>
            <Meter ratio={read(props.threat)} tone={signalTone(read(props.threat))} />
            <span class="text-right text-muted tabular-nums">{formatPercent(read(props.threat))}</span>
          </>
        )}
      </For>
    </div>
  );
}

function EnemyThreatRow(props: { readonly enemy: EnemyThreatSummary; readonly rank: number }): JSX.Element {
  return (
    <div class="flex items-start gap-3 py-2">
      <GameIcon
        src={championIconUrl(props.enemy.champion)}
        label={props.enemy.champion}
        size={32}
        round
        class={props.rank === 0 ? "ring-2 ring-error" : ""}
      />
      <div class="min-w-0 flex-1 space-y-1">
        <div class="flex items-baseline gap-2 text-sm">
          <span class="font-semibold">{props.enemy.champion}</span>
          <span class="text-[11px] text-muted tabular-nums">
            niv. {props.enemy.level} · {props.enemy.kills}/{props.enemy.deaths}/{props.enemy.assists} · {formatGoldCompact(props.enemy.equippedGold)}
          </span>
          <span class="ml-auto text-xs font-bold text-error tabular-nums">{formatPercent(props.enemy.threatWeight)}</span>
        </div>
        <Meter ratio={props.enemy.threatWeight} tone="bg-error/80" />
        <div class="flex flex-wrap items-center gap-1">
          <DamageBar magic={props.enemy.damageProfile.magic} physical={props.enemy.damageProfile.physical} class="mr-1 h-1.5 w-12" />
          <For each={props.enemy.tags}>
            {(tag) => <span class="rounded-sm bg-base-300 px-1.5 text-[10px] text-base-content/80">{tag}</span>}
          </For>
        </div>
      </div>
    </div>
  );
}

export function ThreatPanel(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <section class="scio-panel">
      <PanelHeader title="Analyse de la menace" />
      <div class="grid gap-x-6 gap-y-4 p-4 md:grid-cols-2">
        <div class="space-y-4">
          <DamageProfile threat={props.threat} />
          <Show when={props.threat.alerts.length > 0}>
            <div class="flex flex-wrap gap-1.5">
              <For each={props.threat.alerts}>
                {(alert) => <span class="rounded-sm bg-error/15 px-2 py-0.5 text-xs font-semibold text-error">{alert}</span>}
              </For>
            </div>
          </Show>
          <Signals threat={props.threat} />
        </div>
        <div class="divide-y divide-line">
          <For each={props.threat.enemies}>{(enemy, idx) => <EnemyThreatRow enemy={enemy} rank={idx()} />}</For>
        </div>
      </div>
    </section>
  );
}
