import { createEffect, createSignal, Match, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";

import { ChampSelectView } from "./champ-select/ChampSelectView";
import type { ItemAdvisorAiProps } from "./overlay/ItemAdvisorWidget";
import { OverlayView } from "./overlay/OverlayView";
import { SettingsView } from "./settings/SettingsView";
import { DebugBar } from "./shared/DebugBar";
import { formatModeLabel, formatPhaseLabel } from "./shared/format";
import { isEditableTarget, matchesHotkey } from "./shared/hotkeys";
import { createScioStore, type ScioStore } from "./shared/store";
import type { AppPhase, GameMode } from "./shared/types";

type ActiveTab = "champSelect" | "overlay" | "settings";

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
  if (isEditableTarget(event.target)) {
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

function AppHeader(props: {
  readonly phase: AppPhase;
  readonly gameMode: GameMode | null;
  readonly isMock: boolean;
  readonly tab: ActiveTab;
  readonly onSelectTab: (tab: ActiveTab) => void;
}): JSX.Element {
  return (
    <header class="flex flex-wrap items-center justify-between gap-3 border-b border-base-300 bg-base-200 px-4 py-3">
      <div class="flex items-center gap-3">
        <span class="text-base font-bold tracking-tight">SCIO</span>
        <span
          class="badge badge-sm"
          classList={{
            "badge-warning": props.isMock,
            "badge-success": !props.isMock,
          }}
        >
          {props.isMock ? "MOCK" : "LIVE"}
        </span>
        <span class="badge badge-primary badge-sm">{formatPhaseLabel(props.phase)}</span>
        <span class="badge badge-outline badge-sm">{formatModeLabel(props.gameMode)}</span>
      </div>

      <nav class="tabs tabs-box tabs-sm bg-base-100">
        <button
          type="button"
          class="tab"
          classList={{ "tab-active": props.tab === "champSelect" }}
          onClick={() => {
            props.onSelectTab("champSelect");
          }}
        >
          Champ Select
        </button>
        <button
          type="button"
          class="tab"
          classList={{ "tab-active": props.tab === "overlay" }}
          onClick={() => {
            props.onSelectTab("overlay");
          }}
        >
          Overlay
        </button>
        <button
          type="button"
          class="tab"
          classList={{ "tab-active": props.tab === "settings" }}
          onClick={() => {
            props.onSelectTab("settings");
          }}
        >
          Paramètres
        </button>
      </nav>
    </header>
  );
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

function TabContent(props: {
  readonly tab: ActiveTab;
  readonly store: ScioStore;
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
          isLoadingScreen={isLoading()}
          onSelectOpponent={(name) => {
            props.store.selectOpponentOverride(name);
          }}
          onImportRunes={(page) =>
            void props.store.importRunes(page, props.store.opponentOverride())
          }
        />
      </Match>
      <Match when={props.tab === "overlay"}>
        <OverlayView
          state={props.store.snapshot().inGame}
          decision={props.store.decision()}
          ai={overlayAiProps(props.store)}
          config={props.store.config().overlay}
          mode={props.store.overlayMode()}
          targetItemId={props.store.targetItemId()}
          isStandaloneWindow={false}
          onSelectTargetItem={(id) => {
            props.store.selectTargetItem(id);
          }}
          onRerollAugments={() => void props.store.rerollAugments()}
          onUpdateOverlayConfig={(overlay) => {
            void props.store.updateConfig({ ...props.store.config(), overlay });
          }}
          onSetMode={(mode) => void props.store.setOverlayMode(mode)}
        />
      </Match>
      <Match when={props.tab === "settings"}>
        <SettingsView
          config={props.store.config()}
          championNames={props.store.championNames()}
          secretStatus={props.store.secretStatus()}
          patchStatus={props.store.patchStatus()}
          syncingPatch={props.store.syncingPatch()}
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

  createEffect(() => {
    const phase = props.store.snapshot().phase;
    if (phase === "champSelect") {
      setTab("champSelect");
    } else if (phase === "inGame") {
      setTab("overlay");
    }
  });

  return (
    <div class="flex min-h-screen flex-col bg-base-100 text-base-content">
      <AppHeader
        phase={props.store.snapshot().phase}
        gameMode={props.store.snapshot().gameMode}
        isMock={props.store.snapshot().isMock}
        tab={tab()}
        onSelectTab={(next) => {
          setTab(next);
        }}
      />

      <main class="flex-1 space-y-3 p-4">
        <Show when={props.store.error()}>
          {(msg) => (
            <div role="alert" class="alert alert-error py-2 text-sm">
              <span>{msg()}</span>
            </div>
          )}
        </Show>

        <Show when={props.store.snapshot().lastEventNote}>
          {(note) => (
            <div class="rounded-box border border-base-300 bg-base-200/70 px-3 py-1.5 text-xs text-base-content/75">
              {note()}
            </div>
          )}
        </Show>

        <TabContent tab={tab()} store={props.store} />
      </main>

      <Show when={import.meta.env.DEV}>
        <DebugBar
          activeScenario={props.store.snapshot().activeScenario}
          isMock={props.store.snapshot().isMock}
          phase={props.store.snapshot().phase}
          overlayMode={props.store.overlayMode()}
          onSelectScenario={(scenario) => void props.store.loadScenario(scenario)}
          onSwitchToLive={() => void props.store.setDataSource("live")}
          onAdvanceTime={(delta) => void props.store.advanceTime(delta)}
          onSimulateBack={(gold) => void props.store.simulateBack(gold)}
          onToggleOverlay={() => void props.store.toggleOverlay()}
          onSetOverlayMode={(mode) => void props.store.setOverlayMode(mode)}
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
