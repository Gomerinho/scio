import { Show, type JSX } from "solid-js";

import { activePage } from "../shared/BuildPageBoard";
import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { runeIconUrl, runeName, summonerSpellName } from "../shared/runes";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState } from "../shared/types";

function Done(props: { readonly shown: boolean }): JSX.Element {
  return (
    <span class="w-3.5 shrink-0">
      <Show when={props.shown}>
        <Icon name="check" size={14} class="text-success" />
      </Show>
    </span>
  );
}

export function RunesItem(props: { readonly cs: ChampSelectState; readonly rune: AdaptedRunePage | null }): JSX.Element {
  const keystone = (): number => props.rune?.page.selectedPerkIds[0] ?? 0;
  const styles = (): string =>
    props.rune === null ? "" : `${runeName(props.rune.page.primaryStyleId)} · ${runeName(props.rune.page.subStyleId)}`;
  return (
    <div class="flex min-w-0 items-center gap-2">
      <Done shown={props.cs.runesImported} />
      <GameIcon src={runeIconUrl(keystone())} label={runeName(keystone())} size={30} round class="ring-1 ring-frame" />
      <div class="min-w-0 leading-tight">
        <p class="truncate text-[13px] font-semibold">{runeName(keystone())}</p>
        <p class="truncate text-[11px] text-muted">{styles()}</p>
      </div>
    </div>
  );
}

export function ItemSetItem(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly pageId: string | null;
}): JSX.Element {
  const page = (): ReturnType<typeof activePage> => activePage(props.bundle.buildPages, props.pageId);
  const name = (): string => (props.cs.itemSetName === "" ? (page()?.name ?? "") : props.cs.itemSetName);
  const first = (): number => page()?.items[0]?.item.id ?? 0;
  return (
    <div class="flex min-w-0 items-center gap-2">
      <Done shown={props.cs.itemSetImported} />
      <ItemIcon id={first()} name={name()} size={28} radius={7} class="ring-1 ring-frame" />
      <span class="truncate text-[13px] font-semibold">{name()}</span>
    </div>
  );
}

export function SpellsItem(props: {
  readonly cs: ChampSelectState;
  readonly spells: readonly [number, number];
}): JSX.Element {
  const done = (): boolean => props.spells[0] === props.cs.spells[0] && props.spells[1] === props.cs.spells[1];
  return (
    <div class="flex min-w-0 items-center gap-2">
      <Done shown={done()} />
      <GameIcon src={summonerIconById(props.spells[0])} label={summonerSpellName(props.spells[0])} size={26} radius={7} />
      <GameIcon src={summonerIconById(props.spells[1])} label={summonerSpellName(props.spells[1])} size={26} radius={7} />
      <span class="hidden truncate text-[13px] text-base-content/80 lg:inline">
        <kbd class="scio-kbd">D</kbd> {summonerSpellName(props.spells[0])} <kbd class="scio-kbd">F</kbd>{" "}
        {summonerSpellName(props.spells[1])}
      </span>
    </div>
  );
}
