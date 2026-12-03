import { createSignal, Show, type JSX } from "solid-js";

import { activePage } from "../shared/BuildPageBoard";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState } from "../shared/types";
import { importAll, importChampSelectItemSet, importChampSelectRunes, importChampSelectSpells } from "./champSelectImports";
import { ImportButton } from "./ImportButton";
import { ItemSetItem, RunesItem, SpellsItem } from "./ImportItems";

export function ImportBar(props: {
  readonly store: ScioStore;
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly runePageIdx: number;
}): JSX.Element {
  const rune = (): AdaptedRunePage | null => props.bundle.runePages[props.runePageIdx] ?? props.bundle.runePages[0] ?? null;
  const spells = (): readonly [number, number] | null =>
    activePage(props.bundle.buildPages, props.store.buildChoice().pageId)?.summonerSpells ?? props.bundle.meta.summonerSpells;
  const [importing, setImporting] = createSignal(false);
  const busy = (): boolean => importing() || props.store.importingItemSet();
  const claim = (): boolean => {
    if (busy()) {
      return false;
    }
    setImporting(true);
    return true;
  };
  const settle = (task: Promise<unknown>): void => {
    void task.finally(() => { setImporting(false); });
  };
  return (
    <div class="flex h-[62px] shrink-0 items-center gap-4 border-t border-line bg-panel pr-5 pl-7 lg:gap-6">
      <span class="scio-label hidden shrink-0 lg:inline">{t("À importer")}</span>
      <div class="flex min-w-0 flex-1 items-center gap-4 lg:gap-7">
        <RunesItem cs={props.cs} rune={rune()} />
        <ItemSetItem cs={props.cs} bundle={props.bundle} pageId={props.store.buildChoice().pageId} />
        <Show when={spells()}>{(pair) => <SpellsItem cs={props.cs} spells={pair()} />}</Show>
      </div>
      <ImportButton
        busy={busy()}
        onImportAll={() => { if (claim()) { settle(importAll(props.store, rune()?.page ?? null, spells())); } }}
        actions={[
          { label: t("Importer les runes"), run: () => { if (claim()) { settle(importChampSelectRunes(props.store, rune()?.page ?? null)); } } },
          { label: t("Importer le set d'objets"), run: () => { if (claim()) { settle(importChampSelectItemSet(props.store, props.store.buildChoice().pageId)); } } },
          ...(spells() === null
            ? []
            : [{ label: t("Importer les sorts"), run: () => { const pair = spells(); if (pair !== null && claim()) { settle(importChampSelectSpells(props.store, pair)); } } }]),
        ]}
      />
    </div>
  );
}
