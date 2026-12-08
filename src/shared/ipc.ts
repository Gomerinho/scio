import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { IconManifest } from "./icons";
import type {
  AiProvider, AppConfig, AppSnapshot, AugmentAdviceEnvelope, AugmentEntry, AugmentSynergy,
  BuildChoice, BuildReview, ChampSelectBundle, DataSourceMode, DataSyncStatus, DraftCoach,
  ExploreResult, ExploreRole, ImportItemSetRequest, ImportRunesRequest, InGameState,
  MatchAdviceEnvelope, MatchDebrief, MatchDecision, MatchRecord, MayhemAugmentSnapshot,
  MayhemPickAdvice, MockScenarioId, ModeLayout, OverlayInteractionMode, OverlayStatus,
  OverlayWidget, PersonalStats, PoolRoleKey, PoolSuggestion, SecretStatus, UpdateInfo,
  UpdateProgress, WidgetLayout,
} from "./types";

export const DEFAULT_WIDGET_LAYOUTS: Readonly<Record<OverlayWidget, WidgetLayout>> = {
  goldDiff: { x: 0.8, y: 12.0, width: 20.0, opacity: 0.85 },
  objectives: { x: 80.0, y: 4.0, width: 19.6, opacity: 0.85 },
  items: { x: 2.0, y: 72.0, width: 18.0, opacity: 0.85 },
  summoners: { x: 90.5, y: 30.0, width: 9.0, opacity: 0.85 },
  mayhem: { x: 32.5, y: 2.0, width: 36.0, opacity: 0.85 },
};

export const DEFAULT_MODE_LAYOUT: ModeLayout = {
  enabledWidgets: ["goldDiff", "objectives", "items", "summoners", "mayhem"],
  widgets: DEFAULT_WIDGET_LAYOUTS,
};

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
  language: "fr",
  eloBracket: "emeraldPlus",
  autostart: false,
  autoHideMainOnGameStart: false,
  autoCheckUpdates: true,
  dataSource: "live",
  flashKey: "d",
  lcuLockfilePath: "",
  championPool: { top: [], jungle: [], mid: [], bottom: [], support: [] },
  hotkeys: {
    toggleOverlay: "F8",
    editLayout: "Alt+Shift+E",
    interactiveUnlock: "Alt+Shift+C",
    flashTimers: false,
  },
  overlay: { ...DEFAULT_MODE_LAYOUT, opacity: 0.85, soundAlerts: true, adaptiveHud: true, aram: DEFAULT_MODE_LAYOUT },
  ai: { provider: "off", maxCallsPerGame: 8, model: "gemini-2.5-flash-lite", baseUrl: "" },
};

export const DEFAULT_BUILD_CHOICE: BuildChoice = { championId: 0, pageId: null, targetItemId: null };
export const DEFAULT_SECRET_STATUS: SecretStatus = {
  geminiConfigured: false, geminiHint: "", openAiConfigured: false, openAiHint: "", jevConfigured: false, jevHint: "",
};
export const DEFAULT_OVERLAY_STATUS: OverlayStatus = {
  visibility: "hidden", mode: "locked", hotkeyError: null, hoveredWidget: null,
};

const EMPTY_PLAN = { followedGames: 0, followedWins: 0, ignoredGames: 0, ignoredWins: 0 };
const EMPTY_GROUP = { champions: [], matchups: [], pages: [], augments: [], plan: EMPTY_PLAN };
export const EMPTY_STATS: PersonalStats = { rift: EMPTY_GROUP, aram: EMPTY_GROUP };
export const EMPTY_BUILD_REVIEW: BuildReview = { matchId: null, champions: [], detour: null, milestones: [], firstItem: null };

export type ProviderStatus = "ok" | "network" | "broken";
export type ResolutionSource = "snapshot" | "scraping" | "fallback";

export interface ProviderHealth {
  readonly provider: string;
  readonly status: ProviderStatus;
  readonly detail: string;
  readonly checkedAt: number;
}

export interface MetaHealthReport {
  readonly activeSource: ResolutionSource | null;
  readonly snapshotAgeSecs: number | null;
  readonly snapshotPatch: string | null;
  readonly providers: readonly ProviderHealth[];
}

export interface HitRegion {
  readonly widget: OverlayWidget;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface OverlayPreview {
  readonly state: InGameState;
  readonly decision: MatchDecision;
}

export interface AiAugmentAdviceRequest {
  readonly offered: readonly MayhemAugmentSnapshot[];
  readonly picked: readonly MayhemAugmentSnapshot[];
  readonly rerollsRemaining: number;
  readonly force: boolean;
}

export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

type IpcArgs = Readonly<Record<string, unknown>>;

function isMockPayload<T>(value: unknown, fallback: T): value is T {
  if (Array.isArray(fallback)) {
    return Array.isArray(value);
  }
  return value === null ? fallback === null : typeof value === "object";
}

async function devMock<T>(path: string, method: "GET" | "POST", fallback: T, body?: unknown): Promise<T> {
  if (!import.meta.env.DEV) {
    return fallback;
  }
  try {
    const init: RequestInit =
      body === undefined
        ? { method }
        : { method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
    const response = await fetch(`/__mock${path}`, init);
    if (!response.ok) {
      return fallback;
    }
    const parsed: unknown = await response.json();
    return isMockPayload(parsed, fallback) ? parsed : fallback;
  } catch {
    return fallback;
  }
}

function call<T>(cmd: string, args: IpcArgs | undefined, fallback: T): Promise<T> {
  return isTauriRuntime() ? invoke<T>(cmd, args) : Promise.resolve(fallback);
}

function callOrReject<T>(cmd: string, args: IpcArgs | undefined, msg: string): Promise<T> {
  return isTauriRuntime() ? invoke<T>(cmd, args) : Promise.reject(new Error(msg));
}

function isExploreResult(value: unknown): value is ExploreResult {
  return typeof value === "object" && value !== null && "buildPages" in value;
}

async function devExplore(body: IpcArgs, msg: string): Promise<ExploreResult> {
  if (!import.meta.env.DEV) {
    throw new Error(msg);
  }
  const response = await fetch("/__mock/explore", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const parsed: unknown = await response?.json().catch(() => null);
  if (response?.ok === true && isExploreResult(parsed)) {
    return parsed;
  }
  throw new Error(typeof parsed === "object" && parsed !== null && "error" in parsed && typeof parsed.error === "string" ? parsed.error : msg);
}

function callGet<T>(cmd: string, mockPath: string, fallback: T): Promise<T> {
  return isTauriRuntime() ? invoke<T>(cmd) : devMock(mockPath, "GET", fallback);
}

function callPost<T>(cmd: string, mockPath: string, fallback: T, args?: IpcArgs): Promise<T> {
  return isTauriRuntime() ? invoke<T>(cmd, args) : devMock(mockPath, "POST", fallback, args ?? {});
}

function callSnap(cmd: string, mockPath: string, args?: IpcArgs, mockBody?: unknown): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>(cmd, args)
    : devMock(mockPath, "POST", DEFAULT_SNAPSHOT, mockBody ?? args);
}

export const fetchSnapshot = (): Promise<AppSnapshot> => callGet("get_snapshot", "/snapshot", DEFAULT_SNAPSHOT);
export const fetchConfig = (): Promise<AppConfig> => callGet("get_config", "/config", DEFAULT_CONFIG);
export const persistConfig = (config: AppConfig): Promise<AppConfig> =>
  isTauriRuntime() ? invoke<AppConfig>("save_config", { config }) : devMock("/config", "POST", config, config);
export const fetchMatchDecision = (): Promise<MatchDecision | null> => callPost("get_match_decision", "/decision", null);
export const fetchChampSelectBundle = (
  opponentOverride: string | null,
  roleOverride: PoolRoleKey | null,
): Promise<ChampSelectBundle | null> =>
  callPost("get_champ_select_bundle", "/champ-select/bundle", null, { opponentOverride, roleOverride });
export const searchAugments = (query: string): Promise<readonly AugmentEntry[]> =>
  callPost("search_augments", "/augments/search", [], { query });
export const fetchAugmentRanking = (): Promise<readonly AugmentSynergy[]> =>
  callPost("get_augment_ranking", "/augments/ranking", []);
export const evaluateMayhemAugments = (
  offered: readonly MayhemAugmentSnapshot[],
  picked: readonly MayhemAugmentSnapshot[],
  rerollsRemaining: number,
  rerollAvailable: readonly boolean[],
): Promise<MayhemPickAdvice | null> =>
  callPost("evaluate_mayhem_augments", "/mayhem/evaluate", null, { offered, picked, rerollsRemaining, rerollAvailable });
export const fetchChampionNames = (): Promise<readonly string[]> => callGet("list_champions", "/champions", []);
export const fetchIconManifest = (): Promise<IconManifest | null> => callGet("get_icon_manifest", "/icons", null);
export const fetchSecretStatus = (): Promise<SecretStatus> => callGet("get_secret_status", "/secrets", DEFAULT_SECRET_STATUS);
export const saveAiApiKey = (provider: AiProvider, apiKey: string): Promise<SecretStatus> =>
  callPost("save_ai_api_key", "/secrets/set", DEFAULT_SECRET_STATUS, { provider, apiKey });
export const clearAiApiKey = (provider: AiProvider): Promise<SecretStatus> =>
  callPost("clear_ai_api_key", "/secrets/clear", DEFAULT_SECRET_STATUS, { provider });
export const fetchBuildChoice = (): Promise<BuildChoice> => callGet("get_build_choice", "/build-choice", DEFAULT_BUILD_CHOICE);
export const saveBuildChoice = (choice: BuildChoice): Promise<BuildChoice> =>
  isTauriRuntime() ? invoke<BuildChoice>("set_build_choice", { choice }) : devMock("/build-choice", "POST", choice, choice);
export const fetchDraftCoach = (
  opponentOverride: string | null,
  roleOverride: PoolRoleKey | null,
): Promise<DraftCoach | null> => callPost("get_draft_coach", "/draft-coach", null, { opponentOverride, roleOverride });
export const fetchOverlayPreview = (aram: boolean): Promise<OverlayPreview | null> =>
  callPost("get_overlay_preview", "/overlay/preview", null, { aram });
export const fetchAiMatchAdvice = (force: boolean): Promise<MatchAdviceEnvelope | null> =>
  callPost("get_ai_match_advice", "/ai/match", null, { force });
export const fetchAiAugmentAdvice = (req: AiAugmentAdviceRequest): Promise<AugmentAdviceEnvelope | null> =>
  callPost("get_ai_augment_advice", "/ai/augments", null, {
    offered: req.offered,
    picked: req.picked,
    rerollsRemaining: req.rerollsRemaining,
    force: req.force,
  });

export const fetchPatchStatus = (): Promise<DataSyncStatus | null> => call("get_patch_status", undefined, null);
export const syncPatchData = (): Promise<DataSyncStatus | null> => call("sync_patch_data", { preferredPatch: null }, null);
export const setDataSourceMode = (mode: DataSourceMode): Promise<AppSnapshot> =>
  call("set_data_source", { mode }, { ...DEFAULT_SNAPSHOT, isMock: mode === "mock" });
export const toggleOverlayWindow = (): Promise<OverlayStatus> =>
  call("toggle_overlay", { allowPreview: true }, DEFAULT_OVERLAY_STATUS);
export const fetchOverlayStatus = (): Promise<OverlayStatus> => call("get_overlay_status", undefined, DEFAULT_OVERLAY_STATUS);
export const setOverlayInteractionMode = (mode: OverlayInteractionMode): Promise<OverlayStatus> =>
  call("set_overlay_mode", { mode }, { ...DEFAULT_OVERLAY_STATUS, mode });
export const setOverlayHitRegions = (regions: readonly HitRegion[]): Promise<void> =>
  isTauriRuntime() ? invoke("set_overlay_hit_regions", { regions }) : Promise.resolve();
export const fetchMetaHealth = (): Promise<MetaHealthReport> =>
  call("get_meta_health", undefined, { activeSource: null, snapshotAgeSecs: null, snapshotPatch: null, providers: [] });

export const selectMockScenario = (scenario: MockScenarioId): Promise<AppSnapshot> =>
  callSnap("mock_select_scenario", "/mock/scenario", { scenario });
export const advanceMockTime = (deltaSec: number): Promise<AppSnapshot> =>
  callSnap("mock_advance_time", "/mock/advance", { deltaSec });
export const simulateMockBack = (gold: number): Promise<AppSnapshot> =>
  callSnap("mock_simulate_back", "/mock/back", { gold });
export const toggleMockCombat = (): Promise<AppSnapshot> => callSnap("mock_toggle_combat", "/mock/combat");
export const importRunes = (request: ImportRunesRequest): Promise<AppSnapshot> =>
  callSnap("import_runes", "/mock/import-runes", { request }, request);
export const importItemSet = (request: ImportItemSetRequest): Promise<AppSnapshot> =>
  callSnap("import_item_set", "/mock/import-item-set", { request }, request);
export const importSummonerSpells = (spells: readonly [number, number], expectedChampionId: number): Promise<AppSnapshot> =>
  callSnap("import_summoner_spells", "/mock/import-spells", { spells, expectedChampionId });
export const rerollMockAugments = (): Promise<AppSnapshot> => callSnap("mock_reroll_augments", "/mock/reroll-augments");
export const copyText = (text: string): Promise<void> =>
  isTauriRuntime() ? invoke("copy_text", { text }) : navigator.clipboard.writeText(text);

const NO_MEM = "Mémoire locale indisponible hors application Tauri.";
const NO_UPD = "Mises à jour indisponibles hors application Tauri.";
export const fetchLatestDebrief = (): Promise<MatchDebrief | null> => call("get_latest_debrief", undefined, null);
export const fetchRecentMatches = (limit: number): Promise<readonly MatchRecord[]> => call("get_recent_matches", { limit }, []);
export const fetchDebrief = (matchId: number): Promise<MatchDebrief | null> => call("get_debrief", { matchId }, null);
export const summarizeDebrief = (matchId: number): Promise<MatchDebrief> => callOrReject("summarize_debrief", { matchId }, NO_MEM);
export const listNotedOpponents = (champion: string): Promise<readonly string[]> => call("list_noted_opponents", { champion }, []);
export const fetchMatchupNote = (champion: string, opponent: string): Promise<string> =>
  call("get_matchup_note", { champion, opponent }, "");
export const saveMatchupNote = (champion: string, opponent: string, note: string): Promise<string> =>
  callOrReject("save_matchup_note", { champion, opponent, note }, NO_MEM);
export const fetchPersonalStats = (): Promise<PersonalStats> => call("get_personal_stats", undefined, EMPTY_STATS);
export const fetchBuildReview = (): Promise<BuildReview> => call("get_build_review", undefined, EMPTY_BUILD_REVIEW);
export const importMatchHistory = (): Promise<readonly PoolSuggestion[]> => callOrReject("import_match_history", undefined, NO_MEM);

const NOOP_UNLISTEN: UnlistenFn = () => {};
export const subscribeState = (cb: (snapshot: AppSnapshot) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<AppSnapshot>("scio://state", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeConfig = (cb: (config: AppConfig) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<AppConfig>("scio://config", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeOverlayStatus = (cb: (status: OverlayStatus) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<OverlayStatus>("scio://overlay-status", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeOverlayClick = (cb: (pt: { readonly x: number; readonly y: number }) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<{ x: number; y: number }>("scio://overlay-click", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeBuildChoice = (cb: (choice: BuildChoice) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<BuildChoice>("scio://build-choice", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeFlashTimer = (cb: (roleIndex: number) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<number>("scio://flash-timer", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);
export const subscribeDebrief = (cb: (debrief: MatchDebrief) => void): Promise<UnlistenFn> =>
  isTauriRuntime() ? listen<MatchDebrief>("scio://debrief", (e) => { cb(e.payload); }) : Promise.resolve(NOOP_UNLISTEN);

export const fetchAppVersion = (): Promise<string> => (isTauriRuntime() ? getVersion() : Promise.resolve("dev"));
export const checkForUpdate = (automatic: boolean): Promise<UpdateInfo | null> =>
  callOrReject("check_for_update", { automatic }, NO_UPD);
export const installUpdate = (onProgress: (progress: UpdateProgress) => void): Promise<void> =>
  isTauriRuntime() ? invoke("install_update", { onProgress: new Channel<UpdateProgress>(onProgress) }) : Promise.reject(new Error(NO_UPD));
export type { ExploreResult, ExploreRole };
export const exploreChampion = (champion: string, opponent: string | null, role: ExploreRole): Promise<ExploreResult> =>
  isTauriRuntime()
    ? invoke<ExploreResult>("explore_champion", { champion, opponent, role })
    : devExplore({ champion, opponent, role }, "Fiche champion disponible dans l'application Scio");
