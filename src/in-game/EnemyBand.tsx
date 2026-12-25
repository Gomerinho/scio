import { Index, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { Gold } from "../shared/Gold";
import { t } from "../shared/i18n";
import { championIconUrl, championLoadingUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type { EnemyCounters, EnemyThreatProfile, EnemyThreatSummary, PlannedItem } from "../shared/types";
import { joinNames } from "./names";

const TILE_VEIL = "bg-[linear-gradient(90deg,var(--color-panel)_42%,transparent_85%)]";
const MAX_COUNTERS = 2;

interface CounterItem { readonly item: PlannedItem; readonly champions: readonly string[] }
type Levels = readonly [medium: string, high: string];

const RESISTANCES: readonly (readonly [string, (threat: EnemyThreatProfile) => number, Levels])[] = [
  ["armure", (threat) => threat.armorStacking, ["moyenne", "élevée"]],
  ["résistance magique", (threat) => threat.mrStacking, ["moyenne", "élevée"]],
  ["soins", (threat) => threat.healing, ["moyens", "élevés"]],
];

function carryNames(threat: EnemyThreatProfile): readonly string[] {
  return [threat.primaryThreat, threat.secondaryThreat].flatMap((enemy) => (enemy === null ? [] : [enemy.champion]));
}

function counterItems(counters: readonly EnemyCounters[], targetId: number | null): readonly CounterItem[] {
  const byItem = new Map<number, CounterItem>();
  for (const { champion, items } of counters) {
    for (const item of items) {
      const champions = byItem.get(item.itemId)?.champions ?? [];
      byItem.set(item.itemId, { item, champions: [...champions, champion] });
    }
  }
  return [...byItem.values()]
    .filter((counter) => counter.item.itemId !== targetId)
    .toSorted((a, b) => b.champions.length - a.champions.length)
    .slice(0, MAX_COUNTERS);
}

function levelWord(value: number, levels: Levels): string | null {
  if (value < 0.34) { return null; }
  return value >= 0.6 ? levels[1] : levels[0];
}

function bandTitle(threat: EnemyThreatProfile): string {
  const names = carryNames(threat);
  if (names.length === 0) { return t("Aucune menace ne se détache en face"); }
  return `${joinNames(names)} ${names.length === 1 ? t("est la plus grosse menace") : t("portent leur équipe")}`;
}

function defenses(threat: EnemyThreatProfile): string {
  const notable = RESISTANCES.flatMap(([label, read, levels]) => {
    const word = levelWord(read(threat), levels);
    return word === null ? [] : [`${t(label)} ${t(word)}`];
  });
  return notable.length === 0 ? "" : `${t("En face :")} ${notable.join(", ")}`;
}

function CarryTile(props: { readonly enemy: EnemyThreatSummary }): JSX.Element {
  return (
    <li class="relative flex min-h-22 min-w-0 flex-1 flex-col justify-end overflow-hidden rounded-xs bg-panel px-3 py-2">
      <Show when={championLoadingUrl(props.enemy.champion)}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute inset-y-0 right-0 h-full w-3/5 object-cover [object-position:50%_16%]" />}
      </Show>
      <div class={`absolute inset-0 ${TILE_VEIL}`} />
      <p class="relative text-lg leading-6 font-semibold">{props.enemy.champion}</p>
      <p class="relative text-xs empty:hidden">{props.enemy.tags[0]}</p>
      <p class="relative text-xs text-muted"><Gold amount={props.enemy.equippedGold} role="price" /> {t("d'objets")}</p>
    </li>
  );
}

function OtherEnemy(props: { readonly enemy: EnemyThreatSummary }): JSX.Element {
  return (
    <li class="flex min-w-0 items-center gap-2 text-muted">
      <GameIcon src={championIconUrl(props.enemy.champion)} label={props.enemy.champion} size={32} radius={2} class="brightness-75 grayscale" />
      <span class="min-w-0 leading-4">
        <span class="block font-semibold">{props.enemy.champion}</span>
        <span class="block text-xs empty:hidden">{props.enemy.tags[0]}</span>
      </span>
    </li>
  );
}

function CounterRow(props: { readonly counter: CounterItem }): JSX.Element {
  return (
    <li class="flex min-w-0 items-center gap-3">
      <ItemIcon id={props.counter.item.itemId} name={props.counter.item.name} size={36} radius={4} />
      <span class="min-w-0">
        <span class="block leading-4 font-semibold">{props.counter.item.name}</span>
        <span class="block text-xs text-muted">{t("Conseillé contre")} {joinNames(props.counter.champions)}</span>
      </span>
    </li>
  );
}

export function EnemyBand(props: { readonly threat: EnemyThreatProfile; readonly counters: readonly EnemyCounters[]; readonly targetId: number | null }): JSX.Element {
  const carries = (): readonly EnemyThreatSummary[] =>
    carryNames(props.threat).flatMap((champion) => props.threat.enemies.filter((enemy) => enemy.champion === champion));
  const others = (): readonly EnemyThreatSummary[] => props.threat.enemies.filter((enemy) => !carryNames(props.threat).includes(enemy.champion));
  return (
    <section>
      <h2 class="text-title">{bandTitle(props.threat)}</h2>
      <p class="mt-1 min-h-5 text-muted">{defenses(props.threat)}</p>
      <ul class="mt-4 flex gap-1 empty:hidden"><Index each={carries()}>{(enemy) => <CarryTile enemy={enemy()} />}</Index></ul>
      <ul class="mt-2 grid grid-cols-3 gap-2 empty:hidden"><Index each={others()}>{(enemy) => <OtherEnemy enemy={enemy()} />}</Index></ul>
      <ul class="mt-3 grid grid-cols-2 gap-4 empty:hidden"><Index each={counterItems(props.counters, props.targetId)}>{(counter) => <CounterRow counter={counter()} />}</Index></ul>
    </section>
  );
}
