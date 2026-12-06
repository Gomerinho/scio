import { createEffect, createMemo, createSignal, on, type Accessor, type Setter } from "solid-js";

import type { ChampSelectTab } from "../champ-select/ChampSelectView";
import { createChampionsShell, type ChampionsShell } from "../explorer/champions-model";
import type { HistoryTab } from "../post-game/HistoryView";
import { t } from "../shared/i18n";
import { createMemory, type Memory } from "../shared/memory";
import { createUpdater, type ScioStore, type Updater } from "../shared/store";
import type { AppPhase } from "../shared/types";
import type { Page } from "./Rail";
import { dismissToast, pushToast } from "./toasts";

interface Shell {
  readonly page: Accessor<Page>;
  readonly setPage: Setter<Page>;
  readonly champSelectTab: Accessor<ChampSelectTab>;
  readonly setChampSelectTab: Setter<ChampSelectTab>;
  readonly historyTab: Accessor<HistoryTab>;
  readonly setHistoryTab: Setter<HistoryTab>;
  readonly runePageIdx: Accessor<number>;
  readonly setRunePageIdx: Setter<number>;
  readonly phase: Accessor<AppPhase>;
  readonly updater: Updater;
  readonly memory: Memory;
  readonly memoryError: Accessor<string | null>;
  readonly champions: ChampionsShell;
}

export function createShell(props: { readonly store: ScioStore }): Shell {
  const [page, setPage] = createSignal<Page>("game");
  const [champSelectTab, setChampSelectTab] = createSignal<ChampSelectTab>("build");
  const [historyTab, setHistoryTab] = createSignal<HistoryTab>("games");
  const [runePageIdx, setRunePageIdx] = createSignal(0);
  const champions = createChampionsShell(props);
  const phase = createMemo(() => props.store.snapshot().phase);
  const updater = createUpdater(phase);
  const [memoryError, setMemoryError] = createSignal<string | null>(null);
  const offers = new Map<Page, number>();
  const dismissOffer = (target: Page): void => {
    const id = offers.get(target);
    if (id !== undefined) {
      dismissToast(id);
      offers.delete(target);
    }
  };
  const offerPage = (text: string, target: Page): void => {
    dismissOffer(target);
    if (page() !== target) {
      offers.set(target, pushToast("info", t(text), { label: t("Ouvrir"), run: () => { setPage(target); } }));
    }
  };
  createEffect(() => { dismissOffer(page()); });
  const memory = createMemory(phase, (message) => { setMemoryError(message); }, () => { offerPage("Débrief prêt", "history"); });

  const runePageKey = createMemo(() => {
    const bundle = props.store.champSelectBundle();
    return `${String(props.store.snapshot().champSelect?.localChampionId ?? 0)}:${bundle?.resolvedRole ?? ""}:${bundle?.runePages[0]?.page.name ?? ""}:${String(bundle?.runePages.length ?? 0)}`;
  });
  createEffect(on(runePageKey, () => { setRunePageIdx(0); }));
  createEffect(() => {
    if (phase() !== "champSelect") {
      setChampSelectTab("build");
    }
  });
  createEffect(on(phase, (current) => {
    if (current === "champSelect") {
      offerPage("Sélection des champions en cours", "game");
    } else if (current === "inGame") {
      offerPage("Partie en cours", "game");
    }
  }, { defer: true }));
  createEffect(on(() => props.store.error(), (message) => {
    if (message !== null) {
      pushToast("error", message);
    }
  }, { defer: true }));

  return { page, setPage, champSelectTab, setChampSelectTab, historyTab, setHistoryTab, runePageIdx, setRunePageIdx, phase, updater, memory, memoryError, champions };
}
