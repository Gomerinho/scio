import { Match, Show, Switch, type JSX } from "solid-js";

import type { ActiveTab } from "./AppHeader";
import { ChampSelectView } from "./champ-select/ChampSelectView";
import { IdleChampSelect } from "./explorer/ExplorerPanel";
import { InGameTab } from "./in-game/InGameTab";
import { DebriefView } from "./post-game/DebriefView";
import { SettingsView } from "./settings/SettingsView";
import type { Memory } from "./shared/memory";
import type { ScioStore, Updater } from "./shared/store";
import type { FlashKey, RunePageRecommendation } from "./shared/types";

function importChampSelectRunes(store: ScioStore, page: RunePageRecommendation | null): void {
  void store.importRunes({
    page,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
}

function importChampSelectItemSet(
  store: ScioStore,
  pageId: string | null,
): Promise<boolean> {
  return store.importItemSet({
    pageId,
    opponentOverride: store.opponentOverride(),
    roleOverride: store.roleOverride(),
    expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
  });
}

function importChampSelectSpells(store: ScioStore, spells: readonly [number, number]): void {
  void store.importSpells(spells, store.champSelectBundle()?.meta.championId ?? 0);
}

function setFlashKey(store: ScioStore, flashKey: FlashKey): void {
  void store.updateConfig({ ...store.config(), flashKey });
}

export function TabContent(props: {
  readonly tab: ActiveTab;
  readonly store: ScioStore;
  readonly updater: Updater;
  readonly memory: Memory;
}): JSX.Element {
  const isLoading = (): boolean =>
    props.store.snapshot().phase === "client" &&
    (props.store.snapshot().lastEventNote?.includes("Chargement") ?? false);

  return (
    <Switch>
      <Match when={props.tab === "champSelect"}>
        <ChampSelectView
          state={props.store.snapshot().champSelect}
          gameMode={props.store.snapshot().gameMode}
          bundle={props.store.champSelectBundle()}
          opponentOverride={props.store.opponentOverride()}
          roleOverride={props.store.roleOverride()}
          choicePageId={props.store.buildChoice().pageId}
          flashKey={props.store.config().flashKey}
          draftCoach={props.store.draftCoach()}
          importingItemSet={props.store.importingItemSet()}
          personalStats={props.memory.stats().rift}
          onSelectOpponent={(name) => { props.store.selectOpponentOverride(name); }}
          onSelectRole={(role) => { props.store.selectRoleOverride(role); }}
          onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
          onImportRunes={(page) => { importChampSelectRunes(props.store, page); }}
          onImportItemSet={(pageId) => importChampSelectItemSet(props.store, pageId)}
          onSetFlashKey={(key) => { setFlashKey(props.store, key); }}
          onImportSpells={(spells) => { importChampSelectSpells(props.store, spells); }}
        />
        <Show when={props.store.snapshot().champSelect === null}>
          <IdleChampSelect loading={isLoading()} championNames={props.store.championNames()} />
        </Show>
      </Match>
      <Match when={props.tab === "overlay"}>
        <InGameTab store={props.store} />
      </Match>
      <Match when={props.tab === "debrief"}>
        <DebriefView memory={props.memory} aiProvider={props.store.config().ai.provider} />
      </Match>
      <Match when={props.tab === "settings"}>
        <SettingsView
          config={props.store.config()}
          championNames={props.store.championNames()}
          secretStatus={props.store.secretStatus()}
          patchStatus={props.store.patchStatus()}
          syncingPatch={props.store.syncingPatch()}
          stats={props.memory.stats().rift}
          onImportHistory={props.memory.importHistory}
          updater={props.updater}
          onSave={(next) => void props.store.updateConfig(next)}
          onSaveApiKey={(provider, key) => void props.store.saveApiKey(provider, key)}
          onClearApiKey={(provider) => void props.store.clearApiKey(provider)}
          onSyncPatch={() => void props.store.syncPatch()}
        />
      </Match>
    </Switch>
  );
}
