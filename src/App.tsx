import { createEffect, createMemo, createSignal, Match, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";

import { ChampSelectView } from "./champ-select/ChampSelectView";
import { AppHeader, type ActiveTab } from "./AppHeader";
import { OverlayGuide } from "./overlay/OverlayGuide";
import { OverlayView, type ItemAdvisorAiProps } from "./overlay/OverlayView";
import { SettingsView } from "./settings/SettingsView";
import { DebugBar } from "./shared/DebugBar";
import { isEditableTarget, matchesHotkey } from "./shared/hotkeys";
import { createScioStore, createUpdater, type ScioStore, type Updater } from "./shared/store";
import type { BuildVariant, RunePageRecommendation } from "./shared/types";

function isOverlayWindow(): boolean {
  const params = new URLSearchParams(window.location.search);
  return params.get("window") === "overlay";
}

interface GlobalKeyEvent {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
  readonly target: EventTarget | null;
  readonly preventDefault: () => void;
}

function handleGlobalHotkey(store: ScioStore, event: GlobalKeyEvent): void {
  if (event.key === "Escape" && store.overlayMode() !== "locked") {
    event.preventDefault();
    void store.setOverlayMode("locked");
    return;
  }
  if ("__TAURI_INTERNALS__" in window || isEditableTarget(event.target)) {
    return;
  }
  const hotkeys = store.config().hotkeys;
  if (matchesHotkey(event, hotkeys.toggleOverlay)) {
    event.preventDefault();
    void store.toggleOverlay();
    return;
  }
  if (matchesHotkey(event, hotkeys.editLayout)) {
    event.preventDefault();
    void store.setOverlayMode(store.overlayMode() === "edit" ? "locked" : "edit");
    return;
  }
  if (matchesHotkey(event, hotkeys.interactiveUnlock)) {
    event.preventDefault();
    void store.setOverlayMode(store.overlayMode() === "interactive" ? "locked" : "interactive");
  }
}

function createKeyListener(store: ScioStore): (event: GlobalKeyEvent) => void {
  return (event) => {
    handleGlobalHotkey(store, event);
  };
}

function useScioHotkeys(store: ScioStore): void {
  onMount(() => {
    const listener = createKeyListener(store);
    window.addEventListener("keydown", listener);
    onCleanup(() => {
      window.removeEventListener("keydown", listener);
    });
  });
}

function overlayAiProps(store: ScioStore): ItemAdvisorAiProps {
  return {
    provider: store.config().ai.provider,
    prefsKey: store.aiPrefsKey(),
    envelope: store.aiMatchAdvice(),
    loading: store.aiLoading(),
    onRequest: () => { void store.requestAiMatchAdvice(); },
  };
}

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
  variant: BuildVariant | null,
  variantKey: string,
): Promise<boolean> {
  return store.importItemSet(
    {
      variant,
      opponentOverride: store.opponentOverride(),
      roleOverride: store.roleOverride(),
      expectedChampionId: store.champSelectBundle()?.meta.championId ?? null,
    },
    variantKey,
  );
}

function TabContent(props: {
  readonly tab: ActiveTab;
  readonly store: ScioStore;
  readonly updater: Updater;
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
          selectedBuildVariantIdx={props.store.selectedBuildVariantIdx()}
          importedItemSetKey={props.store.importedItemSetKey()}
          importingItemSet={props.store.importingItemSet()}
          isLoadingScreen={isLoading()}
          onSelectOpponent={(name) => { props.store.selectOpponentOverride(name); }}
          onSelectRole={(role) => { props.store.selectRoleOverride(role); }}
          onSelectBuildVariant={(idx) => { props.store.selectBuildVariantIdx(idx); }}
          onImportRunes={(page) => { importChampSelectRunes(props.store, page); }}
          onImportItemSet={(variant, key) => importChampSelectItemSet(props.store, variant, key)}
        />
      </Match>
      <Match when={props.tab === "overlay"}>
        <div class="flex flex-col gap-5 lg:flex-row lg:items-start">
          <OverlayView
            state={props.store.snapshot().inGame}
            decision={props.store.decision()}
            ai={overlayAiProps(props.store)}
            config={props.store.config().overlay}
            mode={props.store.overlayMode()}
            targetItemId={props.store.targetItemId()}
            isStandaloneWindow={false}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onRerollAugments={() => void props.store.rerollAugments()}
            onUpdateOverlayConfig={(overlay) => { void props.store.updateConfig({ ...props.store.config(), overlay }); }}
            onSetMode={(mode) => void props.store.setOverlayMode(mode)}
          />
          <Show when={props.store.overlayMode() !== "edit"}>
            <div class="lg:ml-auto lg:w-[340px] lg:shrink-0">
              <OverlayGuide />
            </div>
          </Show>
        </div>
      </Match>
      <Match when={props.tab === "settings"}>
        <SettingsView
          config={props.store.config()}
          championNames={props.store.championNames()}
          secretStatus={props.store.secretStatus()}
          patchStatus={props.store.patchStatus()}
          syncingPatch={props.store.syncingPatch()}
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

function MainShell(props: { readonly store: ScioStore }): JSX.Element {
  const [tab, setTab] = createSignal<ActiveTab>("champSelect");
  const phase = createMemo(() => props.store.snapshot().phase);
  const updater = createUpdater(phase);

  createEffect(() => {
    const current = phase();
    if (current === "champSelect") {
      setTab("champSelect");
    } else if (current === "inGame") {
      setTab("overlay");
    }
  });

  return (
    <div class="flex min-h-screen flex-col bg-base-100 text-base-content">
      <AppHeader
        store={props.store}
        phase={phase()}
        updater={updater}
        tab={tab()}
        onSelectTab={(next) => {
          setTab(next);
        }}
      />

      <main class="mx-auto w-full max-w-[1400px] flex-1 space-y-4 px-5 py-4">
        <Show when={props.store.overlayStatus().hotkeyError}>
          {(err) => (
            <div role="alert" class="rounded-sm border border-warning/40 bg-warning/10 px-3 py-2 text-sm text-warning">
              {err()}
            </div>
          )}
        </Show>
        <Show when={props.store.error()}>
          {(msg) => (
            <div role="alert" class="rounded-sm border border-error/40 bg-error/10 px-3 py-2 text-sm text-error">
              {msg()}
            </div>
          )}
        </Show>

        <Show when={props.store.snapshot().lastEventNote}>
          {(note) => <p class="text-xs text-muted">{note()}</p>}
        </Show>

        <TabContent tab={tab()} store={props.store} updater={updater} />
      </main>

      <Show when={import.meta.env.DEV}>
        <DebugBar
          activeScenario={props.store.snapshot().activeScenario}
          isMock={props.store.snapshot().isMock}
          phase={phase()}
          onSelectScenario={(scenario) => void props.store.loadScenario(scenario)}
          onSwitchToLive={() => void props.store.setDataSource("live")}
          onAdvanceTime={(delta) => void props.store.advanceTime(delta)}
          onSimulateBack={(gold) => void props.store.simulateBack(gold)}
        />
      </Show>
    </div>
  );
}

export function App(): JSX.Element {
  const store = createScioStore();
  useScioHotkeys(store);
  const overlayOnly = isOverlayWindow();

  if (overlayOnly) {
    document.documentElement.classList.add("overlay-window");
  }

  return (
    <Show when={overlayOnly} fallback={<MainShell store={store} />}>
      <main class="min-h-screen p-2">
        <OverlayView
          state={store.snapshot().inGame}
          decision={store.decision()}
          ai={overlayAiProps(store)}
          config={store.config().overlay}
          mode={store.overlayMode()}
          targetItemId={store.targetItemId()}
          isStandaloneWindow
          onSelectTargetItem={(id) => { store.selectTargetItem(id); }}
          onRerollAugments={() => { void store.rerollAugments(); }}
          onUpdateOverlayConfig={(overlay) => { void store.updateConfig({ ...store.config(), overlay }); }}
          onSetMode={(mode) => { void store.setOverlayMode(mode); }}
        />
      </main>
    </Show>
  );
}
