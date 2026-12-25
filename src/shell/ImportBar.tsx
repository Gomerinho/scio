import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";

import { activePage } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { ScioStore } from "../shared/store";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState, RunePageRecommendation } from "../shared/types";
import type { ChampSelectTab } from "../champ-select/ChampSelectView";
import { ImportItem, itemSetState, runesState, spellsState } from "./ImportItems";
import { pushToast } from "./toasts";

interface ImportAction { readonly label: string; readonly run: () => void }

function noteOr(store: ScioStore, fallback: string): string {
  return store.snapshot().lastEventNote ?? fallback;
}

async function importChampSelectRunes(store: ScioStore, page: RunePageRecommendation | null, notify = true): Promise<void> {
  await store.importRunes({
    page, opponentOverride: store.opponentOverride(), roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (notify && store.error() === null) { pushToast("success", noteOr(store, "Runes importées")); }
}

async function importChampSelectItemSet(store: ScioStore, pageId: string | null, notify = true): Promise<boolean> {
  const done = await store.importItemSet({
    pageId, opponentOverride: store.opponentOverride(), roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (notify && done) { pushToast("success", noteOr(store, "Pages d'items importées")); }
  return done;
}

async function importChampSelectSpells(store: ScioStore, spells: readonly [number, number], notify = true): Promise<void> {
  await store.importSpells(spells, store.champSelectBundle()?.meta.championId ?? 0);
  if (notify && store.error() === null) { pushToast("success", noteOr(store, "Sorts importés")); }
}

async function importAll(store: ScioStore, page: RunePageRecommendation | null, spells: readonly [number, number] | null): Promise<void> {
  await importChampSelectRunes(store, page, false);
  if (store.error() !== null) { return; }
  if (!(await importChampSelectItemSet(store, store.buildChoice().pageId, false))) {
    pushToast("success", t("Runes importées"));
    return;
  }
  if (spells === null) {
    pushToast("success", t("Runes et objets importés"));
    return;
  }
  await importChampSelectSpells(store, spells, false);
  if (store.error() === null) { pushToast("success", t("Runes, objets et sorts importés")); }
}

const onEscape = (close: () => void) => (event: { readonly key: string }): void => {
  if (event.key === "Escape") { close(); }
};

function ImportButton(props: { readonly busy: boolean; readonly actions: readonly ImportAction[]; readonly onImportAll: () => void }): JSX.Element {
  const [open, setOpen] = createSignal(false);
  createEffect(() => {
    if (!open()) { return; }
    const onKey = onEscape(() => { setOpen(false); });
    document.addEventListener("keydown", onKey);
    onCleanup(() => { document.removeEventListener("keydown", onKey); });
  });
  return (
    <div class="relative flex shrink-0">
      <button
        type="button"
        class="scio-cta rounded-r-none!"
        disabled={props.busy}
        onClick={() => { props.onImportAll(); }}
      >
        {t("Tout importer")}
      </button>
      <button
        type="button"
        class="scio-cta ml-px rounded-l-none! px-3!"
        aria-label={t("Choisir quoi importer")}
        aria-haspopup="menu"
        aria-expanded={open()}
        disabled={props.busy}
        onClick={() => { setOpen(!open()); }}
      >
        <Icon name="chevronDown" size={14} />
      </button>
      <Show when={open()}>
        <div class="fixed inset-0 z-30" onClick={() => { setOpen(false); }} />
        <div role="menu" class="absolute right-0 bottom-full z-40 mb-2 w-64 rounded-sm border border-frame bg-base-200 p-2">
          <For each={props.actions}>
            {(action) => (
              <button
                type="button"
                role="menuitem"
                class="flex w-full items-center rounded-xs px-3 py-2 text-left font-semibold scio-hover disabled:opacity-50"
                disabled={props.busy}
                onClick={() => { setOpen(false); action.run(); }}
              >
                {action.label}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

export function ImportBar(props: {
  readonly store: ScioStore;
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly runePageIdx: number;
  readonly tab: ChampSelectTab;
}): JSX.Element {
  const rune = (): AdaptedRunePage | null => props.bundle.runePages[props.runePageIdx] ?? props.bundle.runePages[0] ?? null;
  const spells = (): readonly [number, number] | null =>
    activePage(props.bundle.buildPages, props.store.buildChoice().pageId)?.summonerSpells ?? props.bundle.meta.summonerSpells;
  const [importing, setImporting] = createSignal(false);
  const busy = (): boolean => importing() || props.store.importingItemSet();
  const claim = (): boolean => {
    if (busy()) { return false; }
    setImporting(true);
    return true;
  };
  const settle = (task: Promise<unknown>): void => { void task.finally(() => { setImporting(false); }); };
  return (
    <div class="flex shrink-0 items-center gap-6 border-t border-line bg-panel px-6 py-2 lg:px-8" classList={{ hidden: props.tab === "draft" && !props.cs.launchImminent }}>
      <div class="flex min-w-0 flex-1 items-center gap-8">
        <ImportItem label={t("Runes")} state={runesState(props.cs, rune())} />
        <ImportItem label={t("Objets")} state={itemSetState(props.cs, props.bundle, props.store.buildChoice().pageId)} />
        <Show when={spells()}>{(pair) => <ImportItem label={t("Sorts")} state={spellsState(props.cs, pair())} />}</Show>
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
