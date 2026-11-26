import { createSignal, For, type JSX } from "solid-js";

import type { AppPhase, MockScenarioId, OverlayInteractionMode } from "./types";

interface DebugBarProps {
  readonly activeScenario: MockScenarioId;
  readonly isMock: boolean;
  readonly phase: AppPhase;
  readonly overlayMode: OverlayInteractionMode;
  readonly onSelectScenario: (scenario: MockScenarioId) => void;
  readonly onSwitchToLive: () => void;
  readonly onAdvanceTime: (deltaSec: number) => void;
  readonly onSimulateBack: (gold: number) => void;
  readonly onToggleOverlay: () => void;
  readonly onSetOverlayMode: (mode: OverlayInteractionMode) => void;
}

const SCENARIOS: readonly { readonly id: MockScenarioId; readonly label: string }[] = [
  { id: "idle", label: "Veille" },
  { id: "champSelectRanked", label: "1. Champ Select" },
  { id: "inGameRift", label: "2. Faille" },
  { id: "inGameAram", label: "3. ARAM" },
  { id: "inGameMayhem", label: "4. Mayhem" },
];

function ScenarioButtons(props: {
  readonly activeScenario: MockScenarioId;
  readonly isMock: boolean;
  readonly onSelectScenario: (scenario: MockScenarioId) => void;
  readonly onSwitchToLive: () => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-1.5">
      <button
        type="button"
        class="btn btn-xs"
        classList={{
          "btn-success": !props.isMock,
          "btn-outline": props.isMock,
        }}
        onClick={() => {
          props.onSwitchToLive();
        }}
      >
        Live LoL
      </button>
      <span class="badge badge-warning badge-xs font-semibold">MOCK DEV</span>
      <For each={SCENARIOS}>
        {(item) => (
          <button
            type="button"
            class="btn btn-xs"
            classList={{
              "btn-primary": props.isMock && props.activeScenario === item.id,
              "btn-ghost": !props.isMock || props.activeScenario !== item.id,
            }}
            onClick={() => {
              props.onSelectScenario(item.id);
            }}
          >
            {item.label}
          </button>
        )}
      </For>
    </div>
  );
}

function OverlayModeControls(props: {
  readonly overlayMode: OverlayInteractionMode;
  readonly onToggleOverlay: () => void;
  readonly onSetOverlayMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  return (
    <>
      <button
        type="button"
        class="btn btn-xs"
        classList={{
          "btn-primary": props.overlayMode === "edit",
          "btn-outline": props.overlayMode !== "edit",
        }}
        onClick={() => {
          props.onSetOverlayMode(props.overlayMode === "edit" ? "locked" : "edit");
        }}
      >
        Éditer
      </button>
      <button
        type="button"
        class="btn btn-xs"
        classList={{
          "btn-accent": props.overlayMode === "interactive",
          "btn-outline": props.overlayMode !== "interactive",
        }}
        onClick={() => {
          props.onSetOverlayMode(props.overlayMode === "interactive" ? "locked" : "interactive");
        }}
      >
        Interactif
      </button>
      <button
        type="button"
        class="btn btn-xs btn-secondary"
        onClick={() => {
          props.onToggleOverlay();
        }}
      >
        Fenêtre Overlay
      </button>
    </>
  );
}

function SimulationControls(props: {
  readonly disabled: boolean;
  readonly overlayMode: OverlayInteractionMode;
  readonly onAdvanceTime: (deltaSec: number) => void;
  readonly onSimulateBack: (gold: number) => void;
  readonly onToggleOverlay: () => void;
  readonly onSetOverlayMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  const [customGold, setCustomGold] = createSignal(1420);

  return (
    <div class="flex flex-wrap items-center gap-1.5">
      <button
        type="button"
        class="btn btn-xs btn-outline tabular-nums"
        disabled={props.disabled}
        onClick={() => {
          props.onAdvanceTime(30);
        }}
      >
        +30s
      </button>
      <button
        type="button"
        class="btn btn-xs btn-outline tabular-nums"
        disabled={props.disabled}
        onClick={() => {
          props.onAdvanceTime(120);
        }}
      >
        +2m
      </button>
      <input
        type="number"
        min="0"
        max="20000"
        step="100"
        value={customGold()}
        class="input input-bordered input-xs w-20 tabular-nums"
        disabled={props.disabled}
        onInput={(event) => {
          const parsed = Math.trunc(Number(event.currentTarget.value));
          if (!Number.isNaN(parsed) && parsed >= 0) {
            setCustomGold(parsed);
          }
        }}
      />
      <button
        type="button"
        class="btn btn-xs btn-accent"
        disabled={props.disabled}
        onClick={() => {
          props.onSimulateBack(customGold());
        }}
      >
        Back
      </button>
      <OverlayModeControls
        overlayMode={props.overlayMode}
        onToggleOverlay={props.onToggleOverlay}
        onSetOverlayMode={props.onSetOverlayMode}
      />
    </div>
  );
}

export function DebugBar(props: DebugBarProps): JSX.Element {
  return (
    <footer class="border-t border-base-300 bg-base-200 px-4 py-2.5">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <ScenarioButtons
          activeScenario={props.activeScenario}
          isMock={props.isMock}
          onSelectScenario={props.onSelectScenario}
          onSwitchToLive={props.onSwitchToLive}
        />
        <SimulationControls
          disabled={!props.isMock || props.phase !== "inGame"}
          overlayMode={props.overlayMode}
          onAdvanceTime={props.onAdvanceTime}
          onSimulateBack={props.onSimulateBack}
          onToggleOverlay={props.onToggleOverlay}
          onSetOverlayMode={props.onSetOverlayMode}
        />
      </div>
    </footer>
  );
}
