import type { ScioStore } from "../shared/store";
import type { RunePageRecommendation } from "../shared/types";
import { t } from "../shared/i18n";
import { pushToast } from "./toasts";

function noteOr(store: ScioStore, fallback: string): string {
  return store.snapshot().lastEventNote ?? fallback;
}

export async function importChampSelectRunes(store: ScioStore, page: RunePageRecommendation | null, notify = true): Promise<void> {
  await store.importRunes({
    page,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (notify && store.error() === null) {
    pushToast("success", noteOr(store, "Runes importées"));
  }
}

export async function importChampSelectItemSet(store: ScioStore, pageId: string | null, notify = true): Promise<boolean> {
  const done = await store.importItemSet({
    pageId,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (notify && done) {
    pushToast("success", noteOr(store, "Pages d'items importées"));
  }
  return done;
}

export async function importChampSelectSpells(store: ScioStore, spells: readonly [number, number], notify = true): Promise<void> {
  await store.importSpells(spells, store.champSelectBundle()?.meta.championId ?? 0);
  if (notify && store.error() === null) {
    pushToast("success", noteOr(store, "Sorts importés"));
  }
}

export async function importAll(
  store: ScioStore,
  page: RunePageRecommendation | null,
  spells: readonly [number, number] | null,
): Promise<void> {
  await importChampSelectRunes(store, page, false);
  if (store.error() !== null) {
    return;
  }
  const itemSetDone = await importChampSelectItemSet(store, store.buildChoice().pageId, false);
  if (!itemSetDone) {
    pushToast("success", t("Runes importées"));
    return;
  }
  if (spells === null) {
    pushToast("success", t("Runes et objets importés"));
    return;
  }
  await importChampSelectSpells(store, spells, false);
  if (store.error() === null) {
    pushToast("success", t("Runes, objets et sorts importés"));
  }
}
