import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import {
  DEFAULT_CONFIG,
  DEFAULT_OVERLAY_STATUS,
  DEFAULT_SECRET_STATUS,
  DEFAULT_SNAPSHOT,
  devMockRequest,
  isAppConfig,
  isAppSnapshot,
  isAugmentList,
  isChampSelectBundle,
  isMatchDecision,
  isMayhemAdvice,
  isSecretStatus,
  isStringList,
} from "./ipc-defaults";
import type {
  AiProvider,
  AppConfig,
  AppSnapshot,
  AugmentEntry,
  ChampSelectBundle,
  DataSourceMode,
  DataSyncStatus,
  MatchDecision,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
  MockScenarioId,
  OverlayInteractionMode,
  OverlayStatus,
  RunePageRecommendation,
  SecretStatus,
} from "./types";

export {
  DEFAULT_CONFIG,
  DEFAULT_OVERLAY_STATUS,
  DEFAULT_SECRET_STATUS,
  DEFAULT_SNAPSHOT,
  DEFAULT_WIDGET_LAYOUTS,
} from "./ipc-defaults";

const STATE_EVENT = "scio://state";
const CONFIG_EVENT = "scio://config";
const OVERLAY_MODE_EVENT = "scio://overlay-mode";
const OVERLAY_STATUS_EVENT = "scio://overlay-status";

export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export function fetchSnapshot(): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("get_snapshot")
    : devMockRequest({
        path: "/snapshot",
        method: "GET",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
      });
}

export function fetchConfig(): Promise<AppConfig> {
  return isTauriRuntime()
    ? invoke<AppConfig>("get_config")
    : devMockRequest({
        path: "/config",
        method: "GET",
        fallback: DEFAULT_CONFIG,
        guard: isAppConfig,
      });
}

export function persistConfig(config: AppConfig): Promise<AppConfig> {
  return isTauriRuntime()
    ? invoke<AppConfig>("save_config", { config })
    : devMockRequest({
        path: "/config",
        method: "POST",
        fallback: config,
        guard: isAppConfig,
        body: config,
      });
}

export function fetchMatchDecision(targetItemId: number | null): Promise<MatchDecision | null> {
  return isTauriRuntime()
    ? invoke<MatchDecision>("get_match_decision", { targetItemId })
    : devMockRequest<MatchDecision | null>({
        path: "/decision",
        method: "POST",
        fallback: null,
        guard: (v): v is MatchDecision | null => v === null || isMatchDecision(v),
        body: { targetItemId },
      });
}

export function fetchChampSelectBundle(
  opponentOverride: string | null,
): Promise<ChampSelectBundle | null> {
  return isTauriRuntime()
    ? invoke<ChampSelectBundle>("get_champ_select_bundle", { opponentOverride })
    : devMockRequest<ChampSelectBundle | null>({
        path: "/champ-select/bundle",
        method: "POST",
        fallback: null,
        guard: (v): v is ChampSelectBundle | null => v === null || isChampSelectBundle(v),
        body: { opponentOverride },
      });
}

export function searchAugments(query: string): Promise<readonly AugmentEntry[]> {
  return isTauriRuntime()
    ? invoke<readonly AugmentEntry[]>("search_augments", { query })
    : devMockRequest({
        path: "/augments/search",
        method: "POST",
        fallback: [],
        guard: isAugmentList,
        body: { query },
      });
}

export function evaluateMayhemAugments(
  offered: readonly MayhemAugmentSnapshot[],
  picked: readonly MayhemAugmentSnapshot[],
  rerollsRemaining: number,
): Promise<MayhemPickAdvice | null> {
  return isTauriRuntime()
    ? invoke<MayhemPickAdvice>("evaluate_mayhem_augments", { offered, picked, rerollsRemaining })
    : devMockRequest<MayhemPickAdvice | null>({
        path: "/mayhem/evaluate",
        method: "POST",
        fallback: null,
        guard: (v): v is MayhemPickAdvice | null => v === null || isMayhemAdvice(v),
        body: { offered, picked, rerollsRemaining },
      });
}

export function fetchChampionNames(): Promise<readonly string[]> {
  return isTauriRuntime()
    ? invoke<readonly string[]>("list_champions")
    : devMockRequest({
        path: "/champions",
        method: "GET",
        fallback: [],
        guard: isStringList,
      });
}

export function fetchSecretStatus(): Promise<SecretStatus> {
  return isTauriRuntime()
    ? invoke<SecretStatus>("get_secret_status")
    : devMockRequest({
        path: "/secrets",
        method: "GET",
        fallback: DEFAULT_SECRET_STATUS,
        guard: isSecretStatus,
      });
}

export function saveAiApiKey(provider: AiProvider, apiKey: string): Promise<SecretStatus> {
  return isTauriRuntime()
    ? invoke<SecretStatus>("save_ai_api_key", { provider, apiKey })
    : devMockRequest({
        path: "/secrets/set",
        method: "POST",
        fallback: DEFAULT_SECRET_STATUS,
        guard: isSecretStatus,
        body: { provider, apiKey },
      });
}

export function clearAiApiKey(provider: AiProvider): Promise<SecretStatus> {
  return isTauriRuntime()
    ? invoke<SecretStatus>("clear_ai_api_key", { provider })
    : devMockRequest({
        path: "/secrets/clear",
        method: "POST",
        fallback: DEFAULT_SECRET_STATUS,
        guard: isSecretStatus,
        body: { provider },
      });
}

export function fetchPatchStatus(): Promise<DataSyncStatus | null> {
  return isTauriRuntime() ? invoke<DataSyncStatus | null>("get_patch_status") : Promise.resolve(null);
}

export function syncPatchData(): Promise<DataSyncStatus | null> {
  return isTauriRuntime() ? invoke<DataSyncStatus>("sync_patch_data", { preferredPatch: null }) : Promise.resolve(null);
}

export function setDataSourceMode(mode: DataSourceMode): Promise<AppSnapshot> {
  return isTauriRuntime() ? invoke<AppSnapshot>("set_data_source", { mode }) : Promise.resolve({ ...DEFAULT_SNAPSHOT, isMock: mode === "mock" });
}

export function toggleOverlayWindow(): Promise<boolean> {
  return isTauriRuntime() ? invoke<boolean>("toggle_overlay", { allowPreview: true }) : Promise.resolve(false);
}

export function fetchOverlayMode(): Promise<OverlayInteractionMode> {
  return isTauriRuntime() ? invoke<OverlayInteractionMode>("get_overlay_mode") : Promise.resolve("locked");
}

export function fetchOverlayStatus(): Promise<OverlayStatus> {
  return isTauriRuntime() ? invoke<OverlayStatus>("get_overlay_status") : Promise.resolve(DEFAULT_OVERLAY_STATUS);
}

export function setOverlayInteractionMode(mode: OverlayInteractionMode): Promise<OverlayInteractionMode> {
  return isTauriRuntime() ? invoke<OverlayInteractionMode>("set_overlay_mode", { mode }) : Promise.resolve(mode);
}

export function selectMockScenario(scenario: MockScenarioId): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_select_scenario", { scenario })
    : devMockRequest({
        path: "/mock/scenario",
        method: "POST",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
        body: { scenario },
      });
}

export function advanceMockTime(deltaSec: number): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_advance_time", { deltaSec })
    : devMockRequest({
        path: "/mock/advance",
        method: "POST",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
        body: { deltaSec },
      });
}

export function simulateMockBack(gold: number): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_simulate_back", { gold })
    : devMockRequest({
        path: "/mock/back",
        method: "POST",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
        body: { gold },
      });
}

export function importRunes(
  page: RunePageRecommendation | null,
  opponentOverride: string | null,
): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("import_runes", { page, opponentOverride })
    : devMockRequest({
        path: "/mock/import-runes",
        method: "POST",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
        body: { page, opponentOverride },
      });
}

export function rerollMockAugments(): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_reroll_augments")
    : devMockRequest({
        path: "/mock/reroll-augments",
        method: "POST",
        fallback: DEFAULT_SNAPSHOT,
        guard: isAppSnapshot,
      });
}

export function subscribeState(onSnapshot: (snapshot: AppSnapshot) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<AppSnapshot>(STATE_EVENT, (ev) => { onSnapshot(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeConfig(onConfig: (config: AppConfig) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<AppConfig>(CONFIG_EVENT, (ev) => { onConfig(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeOverlayMode(onMode: (mode: OverlayInteractionMode) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<OverlayInteractionMode>(OVERLAY_MODE_EVENT, (ev) => { onMode(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeOverlayStatus(onStatus: (status: OverlayStatus) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<OverlayStatus>(OVERLAY_STATUS_EVENT, (ev) => { onStatus(ev.payload); }) : Promise.resolve(() => {});
}
