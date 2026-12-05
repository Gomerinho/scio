import { Match, Switch, type JSX } from "solid-js";

import type { ChampSelectTab } from "./champ-select/tabs";
import type { ChampionsShell } from "./explorer/champions-model";
import { defaultRole } from "./explorer/champions-model";
import { ChampionsPage } from "./explorer/ChampionsPage";
import { HistoryView, type HistoryTab } from "./post-game/HistoryView";
import type { Memory } from "./shared/memory";
import type { ScioStore, Updater } from "./shared/store";
import { OverlayPage, SettingsPage } from "./shell/ConfigPages";
import { GamePage } from "./shell/GamePage";
import type { Page } from "./shell/Rail";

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
  );
}
