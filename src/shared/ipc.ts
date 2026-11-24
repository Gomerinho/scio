import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppConfig, AppSnapshot, MockScenarioId } from "./types";

const STATE_EVENT = "scio://state";
const MOCK_BASE = "/__mock";

export const DEFAULT_SNAPSHOT: AppSnapshot = {
  phase: "idle",
  gameMode: null,
  activeScenario: "idle",
  isMock: true,
  champSelect: null,
  inGame: null,
  lastEventNote: "En attente du client League of Legends",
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

async function devMockRequest<T>(
  path: string,
  method: "GET" | "POST",
  fallback: T,
  body?: unknown,
): Promise<T> {
  if (!import.meta.env.DEV) {
    return fallback;
  }
  try {
    const init: RequestInit =
      body === undefined
        ? { method }
        : {
            method,
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(body),
          };
    const response = await fetch(`${MOCK_BASE}${path}`, init);
    if (!response.ok) {
      return fallback;
    }
    return (await response.json()) as T;
  } catch {
    return fallback;
  }
}

export async function fetchSnapshot(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest("/snapshot", "GET", DEFAULT_SNAPSHOT);
  }
  return invoke<AppSnapshot>("get_snapshot");
}

export async function fetchConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return devMockRequest("/config", "GET", DEFAULT_CONFIG);
  }
  return invoke<AppConfig>("get_config");
}

export async function persistConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return devMockRequest("/config", "POST", config, config);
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
    return devMockRequest("/mock/scenario", "POST", DEFAULT_SNAPSHOT, { scenario });
  }
  return invoke<AppSnapshot>("mock_select_scenario", { scenario });
}

export async function advanceMockTime(deltaSec: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest("/mock/advance", "POST", DEFAULT_SNAPSHOT, { deltaSec });
  }
  return invoke<AppSnapshot>("mock_advance_time", { deltaSec });
}

export async function simulateMockBack(gold: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest("/mock/back", "POST", DEFAULT_SNAPSHOT, { gold });
  }
  return invoke<AppSnapshot>("mock_simulate_back", { gold });
}

export async function importMockRunes(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest("/mock/import-runes", "POST", DEFAULT_SNAPSHOT);
  }
  return invoke<AppSnapshot>("mock_import_runes");
}

export async function rerollMockAugments(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest("/mock/reroll-augments", "POST", DEFAULT_SNAPSHOT);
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
