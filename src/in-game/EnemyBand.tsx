import { For, Show, type JSX } from "solid-js";

import { formatGoldCompact, formatRoleLabel } from "../shared/format";
import { championLoadingUrl, championSplashUrl, roleKey } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import { runeEffect, runeIconUrl, runeName } from "../shared/runes";
import type { EnemyCounters, EnemyThreatProfile, EnemyThreatSummary, InGameState, PlannedItem, PlayerSnapshot } from "../shared/types";

const NAME_MAX_PX = 56;
const NAME_GLYPH_EM = 0.62;
const SPLASH_VEIL = "bg-[linear-gradient(180deg,rgb(10_11_13/0.35)_0%,rgb(10_11_13/0.55)_34%,rgb(10_11_13/0.94)_58%,#0a0b0d_100%)]";
const TILE_VEIL = "bg-[linear-gradient(180deg,rgb(10_11_13/0)_30%,rgb(10_11_13/0.9)_78%,#0a0b0d_100%)]";

interface Foe { readonly enemy: EnemyThreatSummary; readonly rank: number | null; readonly counters: readonly PlannedItem[] }
type Levels = readonly [string, string, string];

const RESISTANCES: readonly (readonly [string, (threat: EnemyThreatProfile) => number, Levels])[] = [
  ["Armure", (threat) => threat.armorStacking, ["Faible", "Moyenne", "Élevée"]],
  ["Résist. magique", (threat) => threat.mrStacking, ["Faible", "Moyenne", "Élevée"]],
  ["Soins", (threat) => threat.healing, ["Faibles", "Moyens", "Élevés"]],
];

const nameSize = (name: string): string =>
  `min(${String(NAME_MAX_PX)}px, calc(100cqw / ${String(Math.max(name.length, 1) * NAME_GLYPH_EM)}))`;

function levelLine(player: PlayerSnapshot | undefined): string {
  if (player === undefined) { return ""; }
  const role = roleKey(player.role);
  return role === null ? `Niv. ${String(player.level)}` : `Niv. ${String(player.level)} · ${formatRoleLabel(role)}`;
}

function RuneImage(props: { readonly id: number; readonly class: string }): JSX.Element {
  return <Show when={runeIconUrl(props.id)}>{(src) => <img src={src()} alt="" draggable={false} class={`shrink-0 ${props.class}`} />}</Show>;
}

function RuneCell(props: { readonly id: number }): JSX.Element {
  return (
    <div class="flex min-w-0 flex-col items-start gap-1.5 leading-tight">
      <RuneImage id={props.id} class="size-[30px]" />
      <span class="text-xs font-semibold">{runeName(props.id)}</span>
      <Show when={runeEffect(props.id)}>{(effect) => <span class="text-[11.5px] text-base-content/70 max-lg:hidden">{effect()}</span>}</Show>
    </div>
  );
}

export function ChampionColumn(props: { readonly game: InGameState }): JSX.Element {
  const local = (): PlayerSnapshot | undefined => props.game.players.find((player) => player.isLocalPlayer);
  const champion = (): string => props.game.activeChampion;
  return (
    <aside class="relative min-h-0 overflow-hidden border-r border-line">
      <Show when={championSplashUrl(champion())}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute inset-0 size-full object-cover [object-position:50%_18%]" />}
      </Show>
      <div class={`absolute inset-0 ${SPLASH_VEIL}`} />
      <div class="@container relative flex h-full flex-col overflow-y-auto px-6 pt-[22px] pb-[18px]">
        <p class="scio-label text-base-content/70">{levelLine(local())}</p>
        <h1 class="mt-3 font-display leading-[0.95] font-bold tracking-[-0.02em] whitespace-nowrap" style={{ "font-size": nameSize(champion()) }}>{champion()}</h1>
        <div class="mt-auto pt-6">
          <Show
            when={props.game.runePerkIds[0]}
            fallback={<Show when={local()?.keystoneRune}>{(name) => <p class="font-display text-lg font-bold">{name()}</p>}</Show>}
          >
            {(keystone) => (
              <div class="space-y-3">
                <div class="grid grid-cols-[40px_minmax(0,1fr)] items-center gap-x-3.5 lg:grid-cols-[52px_minmax(0,1fr)]">
                  <RuneImage id={keystone()} class="size-10 lg:size-[52px]" />
                  <div class="min-w-0">
                    <p class="font-display text-base font-bold lg:text-lg">{runeName(keystone())}</p>
                    <Show when={runeEffect(keystone())}>{(effect) => <p class="text-[12.5px] text-base-content/70">{effect()}</p>}</Show>
                  </div>
                </div>
                <div class="grid grid-cols-3 gap-2"><For each={props.game.runePerkIds.slice(1, 4)}>{(id) => <RuneCell id={id} />}</For></div>
                <div class="h-px bg-line" />
                <div class="grid grid-cols-2 gap-2"><For each={props.game.runePerkIds.slice(4, 6)}>{(id) => <RuneCell id={id} />}</For></div>
              </div>
            )}
          </Show>
        </div>
      </div>
    </aside>
  );
}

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
  if (value >= 0.6) { return levels[2]; }
  return value >= 0.34 ? levels[1] : levels[0];
}

function subline(foe: Foe): string {
  const tag = foe.enemy.tags[0];
  if (foe.rank === null) { return tag ?? ""; }
  const gold = formatGoldCompact(foe.enemy.equippedGold);
  return tag === undefined ? gold : `${tag} · ${gold}`;
}

function FoeTile(props: { readonly foe: Foe }): JSX.Element {
  const carry = (): boolean => props.foe.rank !== null;
  const name = (): string => props.foe.enemy.champion;
  return (
    <div class="relative min-w-0 overflow-hidden rounded-[14px] bg-base-200" classList={{ "flex-1": carry(), "flex-[0.72]": !carry() }}>
      <Show when={championLoadingUrl(name())}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute inset-0 size-full object-cover [object-position:50%_14%]" classList={{ "opacity-50 [filter:grayscale(0.85)]": !carry() }} />}
      </Show>
      <div class={`absolute inset-0 ${TILE_VEIL}`} />
      <Show when={props.foe.rank}>
        {(rank) => <span class="absolute top-2.5 left-3 rounded-full bg-base-content px-2 py-[3px] font-display text-[11px] font-bold tracking-[0.08em] text-base-100">Carry {rank()}</span>}
      </Show>
      <div class="absolute inset-x-0 bottom-0 p-2.5 lg:px-3.5 lg:py-3">
        <p class="truncate font-display leading-none font-bold" classList={{ "text-base lg:text-xl": carry(), "text-xs text-base-content/70 lg:text-[15px]": !carry() }}>{name()}</p>
        <p class="mt-1 hidden h-4 truncate text-[11.5px] leading-4 text-base-content/70 lg:block">{subline(props.foe)}</p>
        <div class="mt-2.5 flex h-8 items-end gap-1.5">
          <For each={props.foe.counters}>{(item) => <ItemIcon id={item.itemId} name={item.name} size={carry() ? 32 : 26} radius={6} class="ring-1 ring-frame" />}</For>
        </div>
      </div>
    </div>
  );
}

export function EnemyBand(props: { readonly threat: EnemyThreatProfile; readonly counters: readonly EnemyCounters[] }): JSX.Element {
  return (
    <div class="space-y-3.5">
      <div class="flex h-[180px] gap-1.5 lg:h-[232px]">
        <For each={foes(props.threat, props.counters)}>{(foe) => <FoeTile foe={foe} />}</For>
      </div>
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
    </div>
  );
}
