import { For, Show, type JSX } from "solid-js";

import { formatGoldCompact } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championLoadingUrl, itemIconUrl } from "../shared/icons";
import type { EnemyCounters, EnemyThreatProfile, EnemyThreatSummary, PlannedItem } from "../shared/types";

const TILE_VEIL = "bg-[linear-gradient(180deg,rgb(10_11_13/0)_30%,rgb(10_11_13/0.9)_78%,#0a0b0d_100%)]";

interface Foe {
  readonly enemy: EnemyThreatSummary;
  readonly rank: number | null;
  readonly counters: readonly PlannedItem[];
}

type Levels = readonly [string, string, string];

const RESISTANCES: readonly (readonly [string, (threat: EnemyThreatProfile) => number, Levels])[] = [
  ["Armure", (threat) => threat.armorStacking, ["Faible", "Moyenne", "Élevée"]],
  ["Résist. magique", (threat) => threat.mrStacking, ["Faible", "Moyenne", "Élevée"]],
  ["Soins", (threat) => threat.healing, ["Faibles", "Moyens", "Élevés"]],
];

function foes(threat: EnemyThreatProfile, counters: readonly EnemyCounters[]): readonly Foe[] {
  const carries = [threat.primaryThreat, threat.secondaryThreat].flatMap((enemy) => (enemy === null ? [] : [enemy.champion]));
  const ordered = [
    ...carries.flatMap((champion) => threat.enemies.filter((enemy) => enemy.champion === champion)),
    ...threat.enemies.filter((enemy) => !carries.includes(enemy.champion)),
  ];
  return ordered.map((enemy) => {
    const rank = carries.indexOf(enemy.champion);
    const items = counters.find((entry) => entry.champion === enemy.champion)?.items ?? [];
    return { enemy, rank: rank === -1 ? null : rank + 1, counters: items.slice(0, rank === -1 ? 1 : 2) };
  });
}

function levelWord(value: number, levels: Levels): string {
  if (value >= 0.6) {
    return levels[2];
  }
  return value >= 0.34 ? levels[1] : levels[0];
}

function subline(foe: Foe): string {
  const tag = foe.enemy.tags[0];
  if (foe.rank === null) {
    return tag ?? "";
  }
  const gold = formatGoldCompact(foe.enemy.equippedGold);
  return tag === undefined ? gold : `${tag} · ${gold}`;
}

function FoeTile(props: { readonly foe: Foe }): JSX.Element {
  const carry = (): boolean => props.foe.rank !== null;
  const name = (): string => props.foe.enemy.champion;

  return (
    <div class="relative min-w-0 overflow-hidden rounded-[14px] bg-base-200" classList={{ "flex-1": carry(), "flex-[0.72]": !carry() }}>
      <Show when={championLoadingUrl(name())}>
        {(src) => (
          <img
            src={src()}
            alt=""
            draggable={false}
            class="absolute inset-0 size-full object-cover [object-position:50%_14%]"
            classList={{ "opacity-50 [filter:grayscale(0.85)]": !carry() }}
          />
        )}
      </Show>
      <div class={`absolute inset-0 ${TILE_VEIL}`} />
      <Show when={props.foe.rank}>
        {(rank) => (
          <span class="absolute top-2.5 left-3 rounded-full bg-base-content px-2 py-[3px] font-display text-[11px] font-bold tracking-[0.08em] text-base-100">
            Carry {rank()}
          </span>
        )}
      </Show>
      <div class="absolute inset-x-0 bottom-0 p-2.5 lg:px-3.5 lg:py-3">
        <p class="truncate font-display leading-none font-bold" classList={{ "text-base lg:text-xl": carry(), "text-xs text-base-content/70 lg:text-[15px]": !carry() }}>
          {name()}
        </p>
        <p class="mt-1 hidden h-4 truncate text-[11.5px] leading-4 text-base-content/70 lg:block">{subline(props.foe)}</p>
        <div class="mt-2.5 flex h-8 items-end gap-1.5">
          <For each={props.foe.counters}>
            {(item) => <GameIcon src={itemIconUrl(item.itemId)} label={item.name} title={item.name} size={carry() ? 32 : 26} radius={6} class="ring-1 ring-frame" />}
          </For>
        </div>
      </div>
    </div>
  );
}

function Resistances(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <div class="flex gap-3.5 lg:gap-6">
      <For each={RESISTANCES}>
        {([label, read, levels]) => (
          <div class="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2.5 gap-y-1.5 text-[12.5px] lg:grid-cols-[auto_minmax(0,1fr)_auto]">
            <span class="truncate text-base-content/70">{label}</span>
            <span class="relative col-span-2 row-start-2 h-1 rounded-full bg-base-300 lg:col-span-1 lg:row-start-auto">
              <span class="absolute inset-y-0 left-0 rounded-full bg-base-content" style={{ width: `${String(Math.max(4, read(props.threat) * 100))}%` }} />
            </span>
            <span class="text-right whitespace-nowrap text-base-content/70">{levelWord(read(props.threat), levels)}</span>
          </div>
        )}
      </For>
    </div>
  );
}

export function EnemyBand(props: { readonly threat: EnemyThreatProfile; readonly counters: readonly EnemyCounters[] }): JSX.Element {
  return (
    <div class="space-y-3.5">
      <div class="flex h-[180px] gap-1.5 lg:h-[232px]">
        <For each={foes(props.threat, props.counters)}>{(foe) => <FoeTile foe={foe} />}</For>
      </div>
      <Resistances threat={props.threat} />
    </div>
  );
}
