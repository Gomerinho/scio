import type { ScioStore } from "../shared/store";
import type { RunePageRecommendation } from "../shared/types";
import { pushToast } from "./toasts";

function noteOr(store: ScioStore, fallback: string): string {
  return store.snapshot().lastEventNote ?? fallback;
}

export async function importChampSelectRunes(store: ScioStore, page: RunePageRecommendation | null): Promise<void> {
  await store.importRunes({
    page,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (store.error() === null) {
    pushToast("success", noteOr(store, "Runes importées"));
  }
}

export async function importChampSelectItemSet(store: ScioStore, pageId: string | null): Promise<boolean> {
  const done = await store.importItemSet({
    pageId,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
  if (done) {
    pushToast("success", noteOr(store, "Pages d'items importées"));
  }
  return done;
}

export async function importChampSelectSpells(store: ScioStore, spells: readonly [number, number]): Promise<void> {
  await store.importSpells(spells, store.champSelectBundle()?.meta.championId ?? 0);
  if (store.error() === null) {
    pushToast("success", noteOr(store, "Sorts importés"));
  }
}

export async function importAll(
  store: ScioStore,
  page: RunePageRecommendation | null,
  spells: readonly [number, number] | null,
): Promise<void> {
  await importChampSelectRunes(store, page);
  if (store.error() !== null) {
    return;
  }
  const itemSetDone = await importChampSelectItemSet(store, store.buildChoice().pageId);
  if (itemSetDone && spells !== null) {
    await importChampSelectSpells(store, spells);
  }
}
