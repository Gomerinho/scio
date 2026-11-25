import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppConfig, AppSnapshot, DataSourceMode, MockScenarioId } from "./types";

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
  dataSource: "live",
  lcuLockfilePath: "",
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

function isObjectRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isAppSnapshot(value: unknown): value is AppSnapshot {
  return isObjectRecord(value) && typeof value["phase"] === "string" && "activeScenario" in value;
}

function isAppConfig(value: unknown): value is AppConfig {
  return isObjectRecord(value) && typeof value["eloBracket"] === "string" && "overlay" in value;
}

interface MockRequest<T> {
  readonly path: string;
  readonly method: "GET" | "POST";
  readonly fallback: T;
  readonly guard: (value: unknown) => value is T;
  readonly body?: unknown;
}

async function devMockRequest<T>(req: MockRequest<T>): Promise<T> {
  if (!import.meta.env.DEV) {
    return req.fallback;
  }
  try {
    const init: RequestInit =
      req.body === undefined
        ? { method: req.method }
        : {
            method: req.method,
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(req.body),
          };
    const response = await fetch(`${MOCK_BASE}${req.path}`, init);
    if (!response.ok) {
      return req.fallback;
    }
    const parsed: unknown = await response.json();
    return req.guard(parsed) ? parsed : req.fallback;
  } catch {
    return req.fallback;
  }
}

export function fetchSnapshot(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/snapshot",
      method: "GET",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
    });
  }
  return invoke<AppSnapshot>("get_snapshot");
}

export function fetchConfig(): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/config",
      method: "GET",
      fallback: DEFAULT_CONFIG,
      guard: isAppConfig,
    });
  }
  return invoke<AppConfig>("get_config");
}

export function persistConfig(config: AppConfig): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/config",
      method: "POST",
      fallback: config,
      guard: isAppConfig,
      body: config,
    });
  }
  return invoke<AppConfig>("save_config", { config });
}

export function setDataSourceMode(mode: DataSourceMode): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return Promise.resolve({ ...DEFAULT_SNAPSHOT, isMock: mode === "mock" });
  }
  return invoke<AppSnapshot>("set_data_source", { mode });
}

export function toggleOverlayWindow(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return Promise.resolve(false);
  }
  return invoke<boolean>("toggle_overlay");
}

export function selectMockScenario(scenario: MockScenarioId): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/mock/scenario",
      method: "POST",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
      body: { scenario },
    });
  }
  return invoke<AppSnapshot>("mock_select_scenario", { scenario });
}

export function advanceMockTime(deltaSec: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/mock/advance",
      method: "POST",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
      body: { deltaSec },
    });
  }
  return invoke<AppSnapshot>("mock_advance_time", { deltaSec });
}

export function simulateMockBack(gold: number): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/mock/back",
      method: "POST",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
      body: { gold },
    });
  }
  return invoke<AppSnapshot>("mock_simulate_back", { gold });
}

export function importRunes(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/mock/import-runes",
      method: "POST",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
    });
  }
  return invoke<AppSnapshot>("import_runes");
}

export function rerollMockAugments(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return devMockRequest({
      path: "/mock/reroll-augments",
      method: "POST",
      fallback: DEFAULT_SNAPSHOT,
      guard: isAppSnapshot,
    });
  }
  return invoke<AppSnapshot>("mock_reroll_augments");
}

export function subscribeState(
  onSnapshot: (snapshot: AppSnapshot) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return Promise.resolve(() => {});
  }
  return listen<AppSnapshot>(STATE_EVENT, (event) => {
    onSnapshot(event.payload);
  });
}
