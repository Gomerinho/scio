import { For, Show, type JSX } from "solid-js";

import { formatGoldCompact } from "../shared/format";
import { t } from "../shared/i18n";
import { championLoadingUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type { EnemyCounters, EnemyThreatProfile, EnemyThreatSummary, PlannedItem } from "../shared/types";

const TILE_VEIL = "bg-[linear-gradient(0deg,var(--color-base-100)_4%,rgb(0_0_0/0.82)_28%,transparent_66%)]";

interface Foe { readonly enemy: EnemyThreatSummary; readonly rank: number | null; readonly counters: readonly PlannedItem[] }
type Levels = readonly [medium: string, high: string];

const RESISTANCES: readonly (readonly [string, (threat: EnemyThreatProfile) => number, Levels])[] = [
  ["armure", (threat) => threat.armorStacking, ["moyenne", "élevée"]],
  ["résistance magique", (threat) => threat.mrStacking, ["moyenne", "élevée"]],
  ["soins", (threat) => threat.healing, ["moyens", "élevés"]],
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

function levelWord(value: number, levels: Levels): string | null {
  if (value < 0.34) { return null; }
  return value >= 0.6 ? levels[1] : levels[0];
}

function bandTitle(threat: EnemyThreatProfile): string {
  const [first, second] = [threat.primaryThreat, threat.secondaryThreat].flatMap((enemy) => (enemy === null ? [] : [enemy.champion]));
  if (first === undefined) { return t("Aucune menace ne se détache en face"); }
  return second === undefined ? `${first} ${t("est la plus grosse menace")}` : `${first} ${t("et")} ${second} ${t("portent leur équipe")}`;
}

function defenses(threat: EnemyThreatProfile): string {
  const notable = RESISTANCES.flatMap(([label, read, levels]) => {
    const word = levelWord(read(threat), levels);
    return word === null ? [] : [`${t(label)} ${t(word)}`];
  });
  return notable.length === 0 ? "" : `${t("En face :")} ${notable.join(", ")}`;
}

function FoeTile(props: { readonly foe: Foe }): JSX.Element {
  const carry = (): boolean => props.foe.rank !== null;
  const name = (): string => props.foe.enemy.champion;
  const detail = (): string => [props.foe.enemy.tags[0], carry() ? `${formatGoldCompact(props.foe.enemy.equippedGold)} ${t("or")}` : undefined].filter((part) => part !== undefined).join(", ");
  return (
    <div class="relative min-w-0 overflow-hidden rounded-xs bg-panel" classList={{ "flex-1": carry(), "flex-[0.7]": !carry() }}>
      <Show when={championLoadingUrl(name())}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute inset-0 size-full object-cover [object-position:50%_14%]" classList={{ "brightness-50 grayscale": !carry() }} />}
      </Show>
      <div class={`absolute inset-0 ${TILE_VEIL}`} />
      <div class="absolute inset-x-3 bottom-3">
        <p class="truncate font-semibold" classList={{ "text-lg": carry(), "text-muted": !carry() }}>{name()}</p>
        <p class="h-4 truncate text-xs text-muted">{detail()}</p>
        <div class="mt-2 flex h-9 items-end gap-1">
          <For each={props.foe.counters}>{(item) => <ItemIcon id={item.itemId} name={item.name} size={carry() ? 36 : 24} radius={4} />}</For>
        </div>
      </div>
    </div>
  );
}

export function EnemyBand(props: { readonly threat: EnemyThreatProfile; readonly counters: readonly EnemyCounters[] }): JSX.Element {
  return (
    <section>
      <h2 class="text-title">{bandTitle(props.threat)}</h2>
      <p class="mt-2 min-h-5 text-muted">{defenses(props.threat)}</p>
      <div class="mt-6 flex h-[240px] gap-1">
        <For each={foes(props.threat, props.counters)}>{(foe) => <FoeTile foe={foe} />}</For>
      </div>
    </section>
  );
}
