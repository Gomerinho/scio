import { For, Show, type JSX } from "solid-js";

import { OverlayControls } from "./overlay/OverlayControls";
import { formatModeLabel, formatPhaseLabel } from "./shared/format";
import { t } from "./shared/i18n";
import type { ScioStore } from "./shared/store";
import type { AppPhase, GameMode } from "./shared/types";
import type { Updater } from "./shared/updater";
import { UpdateBanner } from "./UpdateBanner";

export type ActiveTab = "champSelect" | "overlay" | "debrief" | "settings";

const TABS: readonly (readonly [ActiveTab, string])[] = [
  ["champSelect", "Champ Select"],
  ["overlay", "En jeu"],
  ["debrief", "Débrief"],
  ["settings", "Paramètres"],
];

function PhaseStatus(props: { readonly phase: AppPhase; readonly gameMode: GameMode | null; readonly isMock: boolean }): JSX.Element {
  return (
    <div class="flex items-center gap-2 text-xs">
      <span
        class="h-2 w-2 rounded-full"
        classList={{
          "bg-success": props.phase === "inGame",
          "bg-primary": props.phase === "champSelect",
          "bg-info": props.phase === "client",
          "bg-base-content/30": props.phase === "idle",
        }}
      />
      <span class="font-semibold">{formatPhaseLabel(props.phase)}</span>
      <Show when={props.gameMode !== null}>
        <span class="text-muted">{formatModeLabel(props.gameMode)}</span>
      </Show>
      <Show when={props.isMock}>
        <span class="rounded-sm bg-warning/15 px-1.5 text-[10px] font-bold tracking-wider text-warning">MOCK</span>
      </Show>
    </div>
  );
}

export function AppHeader(props: {
  readonly store: ScioStore;
  readonly phase: AppPhase;
  readonly updater: Updater;
  readonly tab: ActiveTab;
  readonly onSelectTab: (tab: ActiveTab) => void;
}): JSX.Element {
  return (
    <header class="sticky top-0 z-10 border-b border-line bg-base-100">
      <div class="flex flex-wrap items-center gap-x-6 gap-y-2 px-5">
        <span class="py-3 text-sm font-bold tracking-[0.3em] text-accent">SCIO</span>
        <nav class="flex gap-5 self-stretch">
          <For each={TABS}>
            {([id, label]) => (
              <button
                type="button"
                class="-mb-px border-b-2 text-sm font-semibold transition-colors"
                classList={{
                  "border-accent text-base-content": props.tab === id,
                  "border-transparent text-base-content/55 hover:text-base-content": props.tab !== id,
                }}
                onClick={() => { props.onSelectTab(id); }}
              >
                {t(label)}
              </button>
            )}
          </For>
        </nav>
        <PhaseStatus phase={props.phase} gameMode={props.store.snapshot().gameMode} isMock={props.store.snapshot().isMock} />
        <div class="ml-auto">
          <OverlayControls
            status={props.store.overlayStatus()}
            hotkeys={props.store.config().hotkeys}
            onToggleOverlay={() => void props.store.toggleOverlay()}
            onSetMode={(mode) => void props.store.setOverlayMode(mode)}
          />
        </div>
      </div>
      <UpdateBanner updater={props.updater} />
    </header>
  );
}
