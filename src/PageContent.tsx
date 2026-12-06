import { lazy, Match, Suspense, Switch, type JSX } from "solid-js";

import type { ChampSelectTab } from "./champ-select/tabs";
import type { ChampionsShell } from "./explorer/champions-model";
import { defaultRole } from "./explorer/champions-model";
import type { HistoryTab } from "./post-game/HistoryView";
import type { Memory } from "./shared/memory";
import type { ScioStore, Updater } from "./shared/store";
import { GamePage } from "./shell/GamePage";
import type { Page } from "./shell/Rail";

const ChampionsPage = lazy(() => import("./explorer/ChampionsPage").then((m) => ({ default: m.ChampionsPage })));
const HistoryView = lazy(() => import("./post-game/HistoryView").then((m) => ({ default: m.HistoryView })));
const OverlayPage = lazy(() => import("./shell/ConfigPages").then((m) => ({ default: m.OverlayPage })));
const SettingsPage = lazy(() => import("./shell/ConfigPages").then((m) => ({ default: m.SettingsPage })));

export function PageContent(props: {
  readonly page: Page;
  readonly store: ScioStore;
  readonly updater: Updater;
  readonly memory: Memory;
  readonly champSelectTab: ChampSelectTab;
  readonly historyTab: HistoryTab;
  readonly runePageIdx: number;
  readonly onSelectRunePage: (idx: number) => void;
  readonly champions: ChampionsShell;
  readonly onOpenPage: (page: Page) => void;
  readonly onOpenHistory: (tab: HistoryTab, matchId: number | null) => void;
}): JSX.Element {
  const openChampion = (champion: string): void => {
    props.champions.state.pickChampion(champion, defaultRole(champion, props.store.config().championPool, props.memory.matches()));
    props.onOpenPage("champions");
  };
  return (
    <Suspense fallback={null}>
      <Switch>
        <Match when={props.page === "game"}>
          <GamePage
            store={props.store}
            memory={props.memory}
            tab={props.champSelectTab}
            runePageIdx={props.runePageIdx}
            onSelectRunePage={props.onSelectRunePage}
            nav={{
              onOpenPool: () => { props.onOpenPage("champions"); props.champions.openPool(true); },
              onOpenSettings: () => { props.onOpenPage("settings"); },
              onOpenOverlay: () => { props.onOpenPage("overlay"); },
              onOpenChampions: () => { props.onOpenPage("champions"); },
              onOpenChampion: openChampion,
              onOpenDebrief: (matchId) => { props.onOpenHistory("games", matchId); },
              onOpenProgress: () => { props.onOpenHistory("progress", null); },
            }}
          />
        </Match>
        <Match when={props.page === "champions"}>
          <ChampionsPage
            store={props.store}
            memory={props.memory}
            shell={props.champions}
            onBackToHub={() => { props.onOpenPage("game"); }}
          />
        </Match>
        <Match when={props.page === "history"}>
          <HistoryView
            memory={props.memory}
            aiProvider={props.store.config().ai.provider}
            elo={props.store.config().eloBracket}
            tab={props.historyTab}
          />
        </Match>
        <Match when={props.page === "overlay"}>
          <OverlayPage store={props.store} />
        </Match>
        <Match when={props.page === "settings"}>
          <SettingsPage store={props.store} updater={props.updater} />
        </Match>
      </Switch>
    </Suspense>
  );
}
