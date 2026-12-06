import { createEffect, lazy, onCleanup, onMount, Show, Suspense, type JSX } from "solid-js";

import { overlayAiProps } from "./overlay/overlay-view-props";
import { isEditableTarget, matchesHotkey } from "./shared/hotkeys";
import { setLanguage } from "./shared/i18n";
import { createScioStore, type ScioStore } from "./shared/store";

const MainShell = lazy(() => import("./shell/MainShell").then((m) => ({ default: m.MainShell })));
const OverlayView = lazy(() => import("./overlay/OverlayView").then((m) => ({ default: m.OverlayView })));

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

export function App(): JSX.Element {
  const overlayOnly = isOverlayWindow();
  const store = createScioStore(overlayOnly);
  useScioHotkeys(store);
  createEffect(() => {
    const language = store.config().language;
    setLanguage(language);
    document.documentElement.lang = language;
  });

  if (overlayOnly) {
    document.documentElement.classList.add("overlay-window");
  }

  return (
    <Suspense fallback={null}>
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
    </Suspense>
  );
}
