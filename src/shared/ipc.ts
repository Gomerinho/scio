import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke } from "@tauri-apps/api/core";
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
  isAugmentRanking,
  isChampSelectBundle,
  isIconManifest,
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
  AugmentSynergy,
  ChampSelectBundle,
  DataSourceMode,
  DataSyncStatus,
  ImportItemSetRequest,
  ImportRunesRequest,
  MatchDecision,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
  MockScenarioId,
  OverlayInteractionMode,
  OverlayStatus,
  OverlayWidget,
  PoolRoleKey,
  SecretStatus,
  UpdateInfo,
  UpdateProgress,
} from "./types";
import type { IconManifest } from "./icons";

export {
  DEFAULT_CONFIG,
  DEFAULT_OVERLAY_STATUS,
  DEFAULT_SECRET_STATUS,
  DEFAULT_SNAPSHOT,
  DEFAULT_WIDGET_LAYOUTS,
} from "./ipc-defaults";

const STATE_EVENT = "scio://state";
const CONFIG_EVENT = "scio://config";
const OVERLAY_STATUS_EVENT = "scio://overlay-status";
const OVERLAY_CLICK_EVENT = "scio://overlay-click";

export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

function mockSnapPost(path: string, body?: unknown): Promise<AppSnapshot> {
  return devMockRequest({
    path,
    method: "POST",
    fallback: DEFAULT_SNAPSHOT,
    guard: isAppSnapshot,
    body,
  });
}

export function fetchSnapshot(): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("get_snapshot")
    : devMockRequest({ path: "/snapshot", method: "GET", fallback: DEFAULT_SNAPSHOT, guard: isAppSnapshot });
}

export function fetchConfig(): Promise<AppConfig> {
  return isTauriRuntime()
    ? invoke<AppConfig>("get_config")
    : devMockRequest({ path: "/config", method: "GET", fallback: DEFAULT_CONFIG, guard: isAppConfig });
}

export function persistConfig(config: AppConfig): Promise<AppConfig> {
  return isTauriRuntime()
    ? invoke<AppConfig>("save_config", { config })
    : devMockRequest({ path: "/config", method: "POST", fallback: config, guard: isAppConfig, body: config });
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
  roleOverride: PoolRoleKey | null,
): Promise<ChampSelectBundle | null> {
  return isTauriRuntime()
    ? invoke<ChampSelectBundle>("get_champ_select_bundle", { opponentOverride, roleOverride })
    : devMockRequest<ChampSelectBundle | null>({
        path: "/champ-select/bundle",
        method: "POST",
        fallback: null,
        guard: (v): v is ChampSelectBundle | null => v === null || isChampSelectBundle(v),
        body: { opponentOverride, roleOverride },
      });
}

export function searchAugments(query: string): Promise<readonly AugmentEntry[]> {
  return isTauriRuntime()
    ? invoke<readonly AugmentEntry[]>("search_augments", { query })
    : devMockRequest({ path: "/augments/search", method: "POST", fallback: [], guard: isAugmentList, body: { query } });
}

export function fetchAugmentRanking(): Promise<readonly AugmentSynergy[]> {
  return isTauriRuntime()
    ? invoke<readonly AugmentSynergy[]>("get_augment_ranking")
    : devMockRequest({ path: "/augments/ranking", method: "POST", fallback: [], guard: isAugmentRanking, body: {} });
}

export function evaluateMayhemAugments(
  offered: readonly MayhemAugmentSnapshot[],
  picked: readonly MayhemAugmentSnapshot[],
  rerollsRemaining: number,
  rerollAvailable: readonly boolean[],
): Promise<MayhemPickAdvice | null> {
  return isTauriRuntime()
    ? invoke<MayhemPickAdvice>("evaluate_mayhem_augments", { offered, picked, rerollsRemaining, rerollAvailable })
    : devMockRequest<MayhemPickAdvice | null>({
        path: "/mayhem/evaluate",
        method: "POST",
        fallback: null,
        guard: (v): v is MayhemPickAdvice | null => v === null || isMayhemAdvice(v),
        body: { offered, picked, rerollsRemaining, rerollAvailable },
      });
}

export function fetchChampionNames(): Promise<readonly string[]> {
  return isTauriRuntime()
    ? invoke<readonly string[]>("list_champions")
    : devMockRequest({ path: "/champions", method: "GET", fallback: [], guard: isStringList });
}

export function fetchIconManifest(): Promise<IconManifest | null> {
  return isTauriRuntime()
    ? invoke<IconManifest>("get_icon_manifest")
    : devMockRequest<IconManifest | null>({
        path: "/icons",
        method: "GET",
        fallback: null,
        guard: (v): v is IconManifest | null => v === null || isIconManifest(v),
      });
}

export function fetchSecretStatus(): Promise<SecretStatus> {
  return isTauriRuntime()
    ? invoke<SecretStatus>("get_secret_status")
    : devMockRequest({ path: "/secrets", method: "GET", fallback: DEFAULT_SECRET_STATUS, guard: isSecretStatus });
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

export function toggleOverlayWindow(): Promise<OverlayStatus> {
  return isTauriRuntime() ? invoke<OverlayStatus>("toggle_overlay", { allowPreview: true }) : Promise.resolve(DEFAULT_OVERLAY_STATUS);
}

export function fetchOverlayStatus(): Promise<OverlayStatus> {
  return isTauriRuntime() ? invoke<OverlayStatus>("get_overlay_status") : Promise.resolve(DEFAULT_OVERLAY_STATUS);
}

export function setOverlayInteractionMode(mode: OverlayInteractionMode): Promise<OverlayStatus> {
  return isTauriRuntime() ? invoke<OverlayStatus>("set_overlay_mode", { mode }) : Promise.resolve({ ...DEFAULT_OVERLAY_STATUS, mode });
}

export interface HitRegion {
  readonly widget: OverlayWidget;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export function setOverlayHitRegions(regions: readonly HitRegion[]): Promise<void> {
  return isTauriRuntime() ? invoke("set_overlay_hit_regions", { regions }) : Promise.resolve();
}

export function selectMockScenario(scenario: MockScenarioId): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_select_scenario", { scenario })
    : mockSnapPost("/mock/scenario", { scenario });
}

export function advanceMockTime(deltaSec: number): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_advance_time", { deltaSec })
    : mockSnapPost("/mock/advance", { deltaSec });
}

export function simulateMockBack(gold: number): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_simulate_back", { gold })
    : mockSnapPost("/mock/back", { gold });
}

export function importRunes(request: ImportRunesRequest): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("import_runes", { request })
    : mockSnapPost("/mock/import-runes", request);
}

export function importItemSet(request: ImportItemSetRequest): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("import_item_set", { request })
    : mockSnapPost("/mock/import-item-set", request);
}

export function rerollMockAugments(): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("mock_reroll_augments")
    : mockSnapPost("/mock/reroll-augments");
}

export function subscribeState(onSnapshot: (snapshot: AppSnapshot) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<AppSnapshot>(STATE_EVENT, (ev) => { onSnapshot(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeConfig(onConfig: (config: AppConfig) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<AppConfig>(CONFIG_EVENT, (ev) => { onConfig(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeOverlayStatus(onStatus: (status: OverlayStatus) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<OverlayStatus>(OVERLAY_STATUS_EVENT, (ev) => { onStatus(ev.payload); }) : Promise.resolve(() => {});
}

export function subscribeOverlayClick(onClick: (point: { readonly x: number; readonly y: number }) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<{ x: number; y: number }>(OVERLAY_CLICK_EVENT, (ev) => { onClick(ev.payload); }) : Promise.resolve(() => {});
}

export function fetchAppVersion(): Promise<string> {
  return isTauriRuntime() ? getVersion() : Promise.resolve("dev");
}

export function checkForUpdate(automatic: boolean): Promise<UpdateInfo | null> {
  return isTauriRuntime()
    ? invoke<UpdateInfo | null>("check_for_update", { automatic })
    : Promise.reject(new Error("Mises à jour indisponibles hors application Tauri."));
}

export function installUpdate(onProgress: (progress: UpdateProgress) => void): Promise<void> {
  if (!isTauriRuntime()) {
    return Promise.reject(new Error("Mises à jour indisponibles hors application Tauri."));
  }
  return invoke("install_update", { onProgress: new Channel<UpdateProgress>(onProgress) });
}
