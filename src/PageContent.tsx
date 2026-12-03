import { Match, Switch, type JSX } from "solid-js";

import type { ChampSelectTab } from "./champ-select/tabs";
import { ExplorerPanel } from "./explorer/ExplorerPanel";
import { HistoryView } from "./post-game/HistoryView";
import type { Memory } from "./shared/memory";
import type { ScioStore, Updater } from "./shared/store";
import { OverlayPage, PoolPage, SettingsPage } from "./shell/ConfigPages";
import { GamePage } from "./shell/GamePage";
import type { Page } from "./shell/Rail";

export function PageContent(props: {
  readonly page: Page;
  readonly store: ScioStore;
  readonly updater: Updater;
  readonly memory: Memory;
  readonly champSelectTab: ChampSelectTab;
  readonly runePageIdx: number;
  readonly onSelectRunePage: (idx: number) => void;
  readonly onOpenPage: (page: Page) => void;
}): JSX.Element {
  return (
    <Switch>
      <Match when={props.page === "game"}>
        <GamePage
          store={props.store}
          memory={props.memory}
          tab={props.champSelectTab}
          runePageIdx={props.runePageIdx}
          onSelectRunePage={props.onSelectRunePage}
          onOpenPool={() => { props.onOpenPage("pool"); }}
        />
      </Match>
      <Match when={props.page === "explorer"}>
        <ExplorerPanel championNames={props.store.championNames()} />
      </Match>
      <Match when={props.page === "history"}>
        <HistoryView memory={props.memory} aiProvider={props.store.config().ai.provider} />
      </Match>
      <Match when={props.page === "pool"}>
        <PoolPage store={props.store} memory={props.memory} />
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
