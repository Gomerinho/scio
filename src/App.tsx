import { createEffect, createSignal, Match, Show, Switch, type JSX } from "solid-js";

import { ChampSelectView } from "./champ-select/ChampSelectView";
import { OverlayView } from "./overlay/OverlayView";
import { SettingsView } from "./settings/SettingsView";
import { DebugBar } from "./shared/DebugBar";
import { formatModeLabel, formatPhaseLabel } from "./shared/format";
import { createScioStore, type ScioStore } from "./shared/store";
import type { AppPhase, GameMode } from "./shared/types";

type ActiveTab = "champSelect" | "overlay" | "settings";

function isOverlayWindow(): boolean {
  const params = new URLSearchParams(window.location.search);
  return params.get("window") === "overlay";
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

function TabContent(props: {
  readonly tab: ActiveTab;
  readonly store: ScioStore;
}): JSX.Element {
  return (
    <Switch>
      <Match when={props.tab === "champSelect"}>
        <ChampSelectView
          state={props.store.snapshot().champSelect}
          onImportRunes={() => void props.store.importRunes()}
        />
      </Match>
      <Match when={props.tab === "overlay"}>
        <OverlayView
          state={props.store.snapshot().inGame}
          config={props.store.config().overlay}
          onRerollAugments={() => void props.store.rerollAugments()}
        />
      </Match>
      <Match when={props.tab === "settings"}>
        <SettingsView
          config={props.store.config()}
          onSave={(next) => void props.store.updateConfig(next)}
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
          onSelectScenario={(scenario) => void props.store.loadScenario(scenario)}
          onSwitchToLive={() => void props.store.setDataSource("live")}
          onAdvanceTime={(delta) => void props.store.advanceTime(delta)}
          onSimulateBack={(gold) => void props.store.simulateBack(gold)}
          onToggleOverlay={() => void props.store.toggleOverlay()}
        />
      </Show>
    </div>
  );
}

export function App(): JSX.Element {
  const store = createScioStore();
  const overlayOnly = isOverlayWindow();

  if (overlayOnly) {
    document.documentElement.classList.add("overlay-window");
  }

  return (
    <Show when={overlayOnly} fallback={<MainShell store={store} />}>
      <main class="min-h-screen p-4">
        <OverlayView
          state={store.snapshot().inGame}
          config={store.config().overlay}
          onRerollAugments={() => {
            void store.rerollAugments();
          }}
        />
      </main>
    </Show>
  );
}
