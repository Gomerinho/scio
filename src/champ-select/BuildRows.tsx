import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import { summonerSpellName } from "../shared/runes";
import type { PageAlternative, PageSlot } from "../shared/meta-types";
import type { FlashKey, ResolvedItemRef } from "../shared/types";

const FLASH_ID = 4;

function formatGold(amount: number): string {
  return amount.toLocaleString("fr-FR");
}

function Gold(props: { readonly amount: number }): JSX.Element {
  return (
    <Show when={props.amount > 0}>
      <span class="text-[13px] font-semibold text-gold tabular-nums">{formatGold(props.amount)}</span>
    </Show>
  );
}

function Separator(): JSX.Element {
  return <span class="mx-1.5 h-[30px] w-px bg-frame" />;
}

export function BuildRow(props: {
  readonly label: string;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <div class="grid grid-cols-[104px_minmax(0,1fr)] items-center">
      <span class="scio-label">{props.label}</span>
      {props.children()}
    </div>
  );
}

function SpellKeys(props: {
  readonly spells: readonly [number, number];
  readonly flashKey: FlashKey;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const otherKey = (): FlashKey => (props.flashKey === "d" ? "f" : "d");
  const swapLabel = (): string => `${t("Saut éclair sur")} ${otherKey().toUpperCase()}`;
  return (
    <div class="flex items-center gap-2.5">
      <For each={props.spells}>
        {(id, idx) => (
          <span class="relative">
            <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={34} radius={8} title={summonerSpellName(id)} class="ring-1 ring-frame" />
            <kbd class="scio-kbd absolute -right-1.5 -bottom-[5px] min-w-[17px] justify-center bg-panel">{idx() === 0 ? "D" : "F"}</kbd>
          </span>
        )}
      </For>
      <Show when={props.spells.includes(FLASH_ID)}>
        <button
          type="button"
          class="grid size-7 place-items-center rounded-md border border-line text-muted transition-colors hover:text-base-content"
          aria-label={swapLabel()}
          title={swapLabel()}
          onClick={() => { props.onSetFlashKey(otherKey()); }}
        >
          <Icon name="swap" size={14} />
        </button>
      </Show>
    </div>
  );
}

export function StarterLine(props: {
  readonly starters: readonly ResolvedItemRef[];
  readonly boots: ResolvedItemRef | null;
  readonly spells: readonly [number, number] | null;
  readonly flashKey: FlashKey;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const startersGold = (): number => props.starters.reduce((sum, item) => sum + item.totalGold, 0);
  return (
    <div class="flex min-w-0 flex-wrap items-center gap-y-2">
      <Show when={props.starters.length > 0}>
        <div class="flex items-center gap-2">
          <For each={props.starters}>{(item) => <ItemIcon id={item.id} name={item.name} size={34} radius={8} class="ring-1 ring-frame" />}</For>
          <Gold amount={startersGold()} />
        </div>
      </Show>
      <Show when={props.boots}>
        {(boots) => (
          <>
            <Show when={props.starters.length > 0}><Separator /></Show>
            <div class="flex items-center gap-2">
              <span class="scio-label mr-1">{t("Bottes")}</span>
              <ItemIcon id={boots().id} name={boots().name} size={34} radius={8} class="ring-1 ring-frame" />
              <Gold amount={boots().totalGold} />
            </div>
          </>
        )}
      </Show>
      <Show when={props.spells}>
        {(spells) => (
          <>
            <Show when={props.starters.length > 0 || props.boots !== null}><Separator /></Show>
            <div class="flex items-center gap-2">
              <span class="scio-label mr-1">{t("Sorts")}</span>
              <SpellKeys spells={spells()} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

function alternativesTitle(slot: PageSlot): string {
  const lines = slot.alternatives.map((alt) => `${alt.item.name} — ${alt.reason}`);
  return [slot.item.name, ...lines].join("\n");
}

function CoreItem(props: { readonly slot: PageSlot }): JSX.Element {
  return (
    <div class="relative flex min-w-0 items-center gap-[9px]" title={alternativesTitle(props.slot)}>
      <ItemIcon id={props.slot.item.id} name={props.slot.item.name} size={38} radius={8} class="ring-1 ring-frame" />
      <Show when={props.slot.alternatives.length > 0}>
        <span class="absolute top-[25px] left-[23px] grid h-[17px] place-items-center rounded-md border border-frame bg-base-100 px-[5px] text-[10px] font-bold text-base-content/70">
          +{props.slot.alternatives.length}
        </span>
      </Show>
      <div class="min-w-0">
        <p class="line-clamp-2 text-xs leading-tight font-semibold">{props.slot.item.name}</p>
        <Gold amount={props.slot.item.totalGold} />
      </div>
    </div>
  );
}

export function CoreRow(props: { readonly slots: readonly PageSlot[] }): JSX.Element {
  return (
    <div class="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2">
      <For each={props.slots}>
        {(slot, idx) => (
          <>
            <Show when={idx() > 0}>
              <Icon name="chevronRight" size={14} class="text-muted" />
            </Show>
            <CoreItem slot={slot} />
          </>
        )}
      </For>
    </div>
  );
}

export function LaterRow(props: { readonly slots: readonly PageSlot[] }): JSX.Element {
  return (
    <div class="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1.5">
      <For each={props.slots}>
        {(slot) => (
          <div class="flex min-w-0 items-center gap-2" title={alternativesTitle(slot)}>
            <ItemIcon id={slot.item.id} name={slot.item.name} size={30} radius={8} class="ring-1 ring-frame" />
            <span class="truncate text-xs font-semibold">{slot.item.name}</span>
            <Gold amount={slot.item.totalGold} />
          </div>
        )}
      </For>
    </div>
  );
}

export function SituationRow(props: { readonly alternatives: readonly PageAlternative[] }): JSX.Element {
  return (
    <div class="grid grid-cols-2 gap-x-5">
      <For each={props.alternatives}>
        {(alt, idx) => (
          <div
            class="flex min-w-0 items-center gap-2.5 py-1"
            classList={{ "border-b border-line": idx() < 2 && props.alternatives.length > 2 }}
          >
            <ItemIcon id={alt.item.id} name={alt.item.name} size={30} radius={8} class="ring-1 ring-frame" />
            <div class="min-w-0">
              <p class="truncate text-sm leading-tight font-semibold">{alt.item.name}</p>
              <p class="truncate text-xs text-muted">{alt.reason}</p>
            </div>
          </div>
        )}
      </For>
    </div>
  );
}
