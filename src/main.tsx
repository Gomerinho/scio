import "./styles/app.css";

import { createEffect, lazy, onCleanup, onMount, Show, Suspense, type JSX } from "solid-js";
import { render } from "solid-js/web";

import { isEditableTarget, matchesHotkey } from "./shared/hotkeys";
import { setLanguage } from "./shared/i18n";
import { createScioStore, overlayAiProps, type ScioStore } from "./shared/store";

const MainShell = lazy(() => import("./shell/MainShell").then((m) => ({ default: m.MainShell })));
const OverlayView = lazy(() => import("./overlay/OverlayView").then((m) => ({ default: m.OverlayView })));

interface GlobalKeyEvent {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
  readonly target: EventTarget | null;
  readonly preventDefault: () => void;
}

const isOverlayWindow = (): boolean => new URLSearchParams(window.location.search).get("window") === "overlay";

function handleGlobalHotkey(store: ScioStore, event: GlobalKeyEvent): void {
  if (event.key === "Escape" && store.overlayMode() !== "locked") {
    event.preventDefault();
    void store.setOverlayMode("locked");
    return;
  }
  if ("__TAURI_INTERNALS__" in window || isEditableTarget(event.target)) { return; }
  const { toggleOverlay, editLayout, interactiveUnlock } = store.config().hotkeys;
  if (matchesHotkey(event, toggleOverlay)) {
    event.preventDefault();
    void store.toggleOverlay();
  } else if (matchesHotkey(event, editLayout)) {
    event.preventDefault();
    void store.setOverlayMode(store.overlayMode() === "edit" ? "locked" : "edit");
  } else if (matchesHotkey(event, interactiveUnlock)) {
    event.preventDefault();
    void store.setOverlayMode(store.overlayMode() === "interactive" ? "locked" : "interactive");
  }
}

const keyListener = (store: ScioStore) => (event: GlobalKeyEvent): void => { handleGlobalHotkey(store, event); };

function App(): JSX.Element {
  const overlayOnly = isOverlayWindow();
  const store = createScioStore(overlayOnly);
  onMount(() => {
    const listener = keyListener(store);
    window.addEventListener("keydown", listener);
    onCleanup(() => { window.removeEventListener("keydown", listener); });
  });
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

window.print = () => {};
window.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); }
}, true);
if (isOverlayWindow()) {
  window.addEventListener("contextmenu", (event) => { event.preventDefault(); }, true);
}
const root = document.querySelector("#root");
if (root !== null) {
  render(() => <App />, root);
}
