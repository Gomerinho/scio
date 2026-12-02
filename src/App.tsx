import { createEffect, createMemo, createSignal, onCleanup, onMount, Show, type JSX } from "solid-js";

import { AppHeader, type ActiveTab } from "./AppHeader";
import { overlayAiProps } from "./in-game/InGameTab";
import { OverlayView } from "./overlay/OverlayView";
import { DebugBar } from "./shared/DebugBar";
import { isEditableTarget, matchesHotkey } from "./shared/hotkeys";
import { setLanguage } from "./shared/i18n";
import { createMemory } from "./shared/memory";
import { createScioStore, createUpdater, type ScioStore } from "./shared/store";
import { TabContent } from "./TabContent";

export function isOverlayWindow(): boolean {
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

function MainShell(props: { readonly store: ScioStore }): JSX.Element {
  const [tab, setTab] = createSignal<ActiveTab>("champSelect");
  const phase = createMemo(() => props.store.snapshot().phase);
  const updater = createUpdater(phase);
  const [memoryError, setMemoryError] = createSignal<string | null>(null);
  const memory = createMemory(phase, (message) => { setMemoryError(message); }, () => {
    if (phase() === "client" || phase() === "idle") {
      setTab("debrief");
    }
  });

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

        <Show when={memoryError()}>
          {(msg) => (
            <div role="alert" class="rounded-sm border border-error/40 bg-error/10 px-3 py-2 text-sm text-error">
              {msg()}
            </div>
          )}
        </Show>

        <Show when={props.store.snapshot().lastEventNote}>
          {(note) => <p class="text-xs text-muted">{note()}</p>}
        </Show>

        <TabContent tab={tab()} store={props.store} updater={updater} memory={memory} />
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
          onToggleCombat={() => void props.store.toggleCombat()}
        />
      </Show>
    </div>
  );
}

export function App(): JSX.Element {
  const store = createScioStore();
  useScioHotkeys(store);
  const overlayOnly = isOverlayWindow();
  createEffect(() => {
    const language = store.config().language;
    setLanguage(language);
    document.documentElement.lang = language;
  });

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
          hoveredWidget={store.overlayStatus().hoveredWidget}
          isStandaloneWindow
          onSelectTargetItem={(id) => { store.selectTargetItem(id); }}
          onSelectBuildPage={(pageId) => { store.selectBuildPage(store.championId(), pageId); }}
          onRerollAugments={() => { void store.rerollAugments(); }}
          onUpdateOverlayConfig={(overlay) => { void store.updateConfig({ ...store.config(), overlay }); }}
          onSetMode={(mode) => { void store.setOverlayMode(mode); }}
        />
      </main>
    </Show>
  );
}
