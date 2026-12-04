import type {
  AppConfig,
  AppSnapshot,
  AugmentAdviceEnvelope,
  AugmentEntry,
  AugmentSynergy,
  BuildChoice,
  ChampSelectBundle,
  MatchAdviceEnvelope,
  MatchDecision,
  MayhemPickAdvice,
  ModeLayout,
  OverlayStatus,
  OverlayWidget,
  SecretStatus,
  WidgetLayout,
} from "./types";
import type { IconManifest } from "./icons";

const MOCK_BASE = "/__mock";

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
  championPool: {
    top: [],
    jungle: [],
    mid: [],
    bottom: [],
    support: [],
  },
  hotkeys: {
    toggleOverlay: "F8",
    editLayout: "Alt+Shift+E",
    interactiveUnlock: "Alt+Shift+C",
    flashTimers: false,
  },
  overlay: {
    ...DEFAULT_MODE_LAYOUT,
    opacity: 0.85,
    soundAlerts: true,
    adaptiveHud: true,
    aram: DEFAULT_MODE_LAYOUT,
  },
  ai: {
    provider: "off",
    maxCallsPerGame: 8,
    model: "gemini-2.5-flash-lite",
    baseUrl: "",
  },
};

export const DEFAULT_BUILD_CHOICE: BuildChoice = { championId: 0, pageId: null, targetItemId: null };

export const DEFAULT_SECRET_STATUS: SecretStatus = {
  geminiConfigured: false,
  geminiHint: "",
  openAiConfigured: false,
  openAiHint: "",
  jevConfigured: false,
  jevHint: "",
};

export const DEFAULT_OVERLAY_STATUS: OverlayStatus = {
  visibility: "hidden",
  mode: "locked",
  hotkeyError: null,
  hoveredWidget: null,
};

function isObjectRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

export function isAppSnapshot(value: unknown): value is AppSnapshot {
  return isObjectRecord(value) && typeof value["phase"] === "string" && "activeScenario" in value;
}

export function isAppConfig(value: unknown): value is AppConfig {
  if (!isObjectRecord(value) || typeof value["eloBracket"] !== "string") {
    return false;
  }
  const overlay = value["overlay"];
  return (
    isObjectRecord(overlay) &&
    isObjectRecord(overlay["widgets"]) &&
    isObjectRecord(overlay["aram"]) &&
    isObjectRecord(value["championPool"]) &&
    isObjectRecord(value["hotkeys"])
  );
}

export function isMatchDecision(value: unknown): value is MatchDecision {
  return isObjectRecord(value) && "gold" in value && "threat" in value && "itemization" in value && Array.isArray(value["buildPages"]);
}

export function isBuildChoice(value: unknown): value is BuildChoice {
  return isObjectRecord(value) && typeof value["championId"] === "number" && "pageId" in value && "targetItemId" in value;
}

export function isChampSelectBundle(value: unknown): value is ChampSelectBundle {
  return isObjectRecord(value) && "meta" in value && "counters" in value && Array.isArray(value["buildPages"]);
}

export function isSecretStatus(value: unknown): value is SecretStatus {
  return isObjectRecord(value) && typeof value["geminiConfigured"] === "boolean";
}

export function isAugmentList(value: unknown): value is readonly AugmentEntry[] {
  return Array.isArray(value);
}

export function isAugmentRanking(value: unknown): value is readonly AugmentSynergy[] {
  return Array.isArray(value);
}

export function isIconManifest(value: unknown): value is IconManifest {
  return isObjectRecord(value) && typeof value["patch"] === "string" && isObjectRecord(value["champions"]);
}

export function isStringList(value: unknown): value is readonly string[] {
  return Array.isArray(value) && value.every((entry) => typeof entry === "string");
}

export function isMayhemAdvice(value: unknown): value is MayhemPickAdvice {
  return isObjectRecord(value) && Array.isArray(value["evaluations"]);
}

export function isMatchAdviceEnvelope(value: unknown): value is MatchAdviceEnvelope {
  return isObjectRecord(value) && isObjectRecord(value["advice"]) && isObjectRecord(value["budget"]);
}

export function isAugmentAdviceEnvelope(value: unknown): value is AugmentAdviceEnvelope {
  if (!isObjectRecord(value) || !isObjectRecord(value["advice"]) || !isObjectRecord(value["budget"])) {
    return false;
  }
  return Array.isArray(value["advice"]["scores"]);
}

export interface MockRequest<T> {
  readonly path: string;
  readonly method: "GET" | "POST";
  readonly fallback: T;
  readonly guard: (value: unknown) => value is T;
  readonly body?: unknown;
}

export async function devMockRequest<T>(req: MockRequest<T>): Promise<T> {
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
