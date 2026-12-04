import { Match, Show, Switch, type JSX } from "solid-js";

import { ChampSelectView } from "../champ-select/ChampSelectView";
import type { ChampSelectTab } from "../champ-select/tabs";
import { InGameTab } from "../in-game/InGameTab";
import { DebriefView } from "../post-game/DebriefView";
import { PersonalStatsPanel } from "../post-game/PersonalStatsPanel";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import type { FlashKey } from "../shared/types";

function IdleChampSelect(props: { readonly loading: boolean }): JSX.Element {
  return (
    <div class="scio-panel px-6 py-14 text-center">
      <h2 class="text-base font-semibold">
        {t(props.loading ? "Chargement de la partie" : "Pas de sélection des champions en cours")}
      </h2>
      <p class="mt-1 text-sm text-base-content/60">
        {t(props.loading
          ? "L'overlay s'affichera tout seul dès ton arrivée sur la carte."
          : "Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection.")}
      </p>
    </div>
  );
}

function setFlashKey(store: ScioStore, flashKey: FlashKey): void {
  void store.updateConfig({ ...store.config(), flashKey });
}

export function GamePage(props: {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly tab: ChampSelectTab;
  readonly runePageIdx: number;
  readonly onSelectRunePage: (idx: number) => void;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const isLoading = (): boolean =>
    props.store.snapshot().phase === "client" &&
    (props.store.snapshot().lastEventNote?.includes("Chargement") ?? false);

  return (
    <Switch>
      <Match when={props.store.snapshot().champSelect !== null}>
        <ChampSelectView
          tab={props.tab}
          state={props.store.snapshot().champSelect}
          gameMode={props.store.snapshot().gameMode}
          bundle={props.store.champSelectBundle()}
          opponentOverride={props.store.opponentOverride()}
          roleOverride={props.store.roleOverride()}
          choicePageId={props.store.buildChoice().pageId}
          flashKey={props.store.config().flashKey}
          draftCoach={props.store.draftCoach()}
          runePageIdx={props.runePageIdx}
          personalStats={props.memory.stats().rift}
          onSelectOpponent={(name) => { props.store.selectOpponentOverride(name); }}
          onSelectRole={(role) => { props.store.selectRoleOverride(role); }}
          onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
          onSelectRunePage={props.onSelectRunePage}
          onSetFlashKey={(key) => { setFlashKey(props.store, key); }}
          onOpenPool={props.onOpenPool}
        />
      </Match>
      <Match when={props.store.snapshot().phase === "inGame"}>
        <InGameTab store={props.store} matchups={props.memory.stats().rift.matchups} />
      </Match>
      <Match when={true}>
        <div class="space-y-3.5">
          <IdleChampSelect loading={isLoading()} />
          <Show when={props.memory.debrief() !== null}>
            <DebriefView memory={props.memory} aiProvider={props.store.config().ai.provider} />
            <PersonalStatsPanel stats={props.memory.stats()} />
          </Show>
        </div>
      </Match>
    </Switch>
  );
}
