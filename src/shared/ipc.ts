import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppConfig, AppSnapshot, MockScenarioId } from "./types";

const STATE_EVENT = "scio://state";

export const DEFAULT_SNAPSHOT: AppSnapshot = {
  phase: "idle",
  gameMode: null,
  activeScenario: "idle",
  isMock: true,
  champSelect: null,
  inGame: null,
  lastEventNote: "Mode aperçu navigateur — lancer via tauri dev pour le backend Rust",
};

export const DEFAULT_CONFIG: AppConfig = {
  eloBracket: "emeraldPlus",
  autostart: false,
  hotkeys: {
    toggleOverlay: "F8",
    editLayout: "Alt+Shift+E",
    interactiveUnlock: "Alt+Shift+C",
  },
  overlay: {
    opacity: 0.88,
    enabledWidgets: ["goldDiff", "objectives", "items", "summoners", "mayhem"],
  },
  ai: {
    provider: "off",
    maxCallsPerGame: 8,
    model: "gemini-2.5-flash-lite",
    baseUrl: "",
  },
};

export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function fetchSnapshot(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return DEFAULT_SNAPSHOT;
  }
  return invoke<AppSnapshot>("get_snapshot");
}

export async function fetchConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return DEFAULT_CONFIG;
  }
  return invoke<AppConfig>("get_config");
}

export async function persistConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return config;
  }
  return invoke<AppConfig>("save_config", { config });
}

export async function toggleOverlayWindow(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  return invoke<boolean>("toggle_overlay");
}

export async function selectMockScenario(scenario: MockScenarioId): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return { ...DEFAULT_SNAPSHOT, activeScenario: scenario };
  }
  return invoke<AppSnapshot>("mock_select_scenario", { scenario });
}

export async function advanceMockTime(deltaSec: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return DEFAULT_SNAPSHOT;
  }
  return invoke<AppSnapshot>("mock_advance_time", { deltaSec });
}

export async function simulateMockBack(gold: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return DEFAULT_SNAPSHOT;
  }
  return invoke<AppSnapshot>("mock_simulate_back", { gold });
}

export async function importMockRunes(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return DEFAULT_SNAPSHOT;
  }
  return invoke<AppSnapshot>("mock_import_runes");
}

export async function rerollMockAugments(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return DEFAULT_SNAPSHOT;
  }
  return invoke<AppSnapshot>("mock_reroll_augments");
}

export async function subscribeState(
  onSnapshot: (snapshot: AppSnapshot) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return listen<AppSnapshot>(STATE_EVENT, (event) => {
    onSnapshot(event.payload);
  });
}
