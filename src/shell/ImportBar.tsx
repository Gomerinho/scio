import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";

import { activePage } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { ScioStore } from "../shared/store";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState, RunePageRecommendation } from "../shared/types";
import { ItemSetItem, RunesItem, SpellsItem } from "./ImportItems";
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
        class="inline-flex h-9 items-center gap-2 rounded-l-full bg-signal pr-3.5 pl-4 text-sm font-bold text-signal-ink transition-[filter] hover:brightness-110 disabled:opacity-50"
        disabled={props.busy}
        onClick={() => { props.onImportAll(); }}
      >
        <Icon name="download" size={16} />
        {t("Tout importer")}
      </button>
      <button
        type="button"
        class="inline-flex h-9 w-8 items-center justify-center rounded-r-full border-l border-signal-ink/25 bg-signal text-signal-ink transition-[filter] hover:brightness-110 disabled:opacity-50"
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
        <div role="menu" class="absolute right-0 bottom-full z-40 mb-2 w-64 rounded-xl border border-frame bg-base-300 p-1.5">
          <For each={props.actions}>
            {(action) => (
              <button
                type="button"
                role="menuitem"
                class="flex w-full items-center rounded-lg px-3 py-2 text-left text-[13px] font-semibold hover:bg-base-200 disabled:opacity-50"
                disabled={props.busy}
                onClick={() => { setOpen(false); action.run(); }}
              >
                {action.label}
              </button>
            )}
          </For>
          <p class="px-3 pt-1.5 pb-1 text-[11px] leading-snug text-muted">{t("Import uniquement sur ton clic, conforme aux règles Riot")}</p>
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
