import { For, Show, type JSX } from "solid-js";

import { activePage } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { runeIconUrl, runeName, summonerSpellName } from "../shared/runes";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState } from "../shared/types";

const SHOWN_ITEMS = 3;

function Done(props: { readonly shown: boolean }): JSX.Element {
  return <Show when={props.shown}><Icon name="check" size={16} class="text-success" /></Show>;
}

export function RunesItem(props: { readonly cs: ChampSelectState; readonly rune: AdaptedRunePage | null }): JSX.Element {
  const keystone = (): number => props.rune?.page.selectedPerkIds[0] ?? 0;
  return (
    <div class="flex min-w-0 items-center gap-2" title={runeName(keystone())}>
      <GameIcon src={runeIconUrl(keystone())} label={runeName(keystone())} size={32} round class="bg-transparent!" />
      <span class="truncate font-semibold max-lg:hidden">{runeName(keystone())}</span>
      <Done shown={props.cs.runesImported} />
    </div>
  );
}

export function ItemSetItem(props: { readonly cs: ChampSelectState; readonly bundle: ChampSelectBundle; readonly pageId: string | null }): JSX.Element {
  const page = (): ReturnType<typeof activePage> => activePage(props.bundle.buildPages, props.pageId);
  return (
    <div class="flex min-w-0 items-center gap-2" title={page()?.name}>
      <For each={(page()?.items ?? []).slice(0, SHOWN_ITEMS)}>{(slot, idx) => <ItemIcon id={slot.item.id} name={slot.item.name} size={32} radius={4} class={idx() > 0 ? "max-lg:hidden" : ""} />}</For>
      <Done shown={props.cs.itemSetImported} />
    </div>
  );
}

export function SpellsItem(props: { readonly cs: ChampSelectState; readonly spells: readonly [number, number] }): JSX.Element {
  return (
    <div class="flex shrink-0 items-center gap-2">
      <For each={props.spells}>{(id) => <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={32} radius={4} title={summonerSpellName(id)} />}</For>
      <Done shown={props.spells[0] === props.cs.spells[0] && props.spells[1] === props.cs.spells[1]} />
    </div>
  );
}
