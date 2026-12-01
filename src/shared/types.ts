export type {
  AdviceSource,
  AiBudgetStatus,
  AugmentAdvice,
  AugmentAdviceEnvelope,
  AugmentDecisionChoice,
  AugmentScoreAdvice,
  MatchAdvice,
  MatchAdviceEnvelope,
  SittingComponentChoice,
  WinCondition,
} from "./ai-types";
export type {
  BackBasket,
  BasketItem,
  ComponentOrderPlan,
  ComponentPriorityStep,
  DamageProfile,
  EnemySummonerCooldowns,
  EnemyThreatProfile,
  EnemyThreatSummary,
  ItemizationAdvice,
  LaneGoldDiff,
  MatchDecision,
  MayhemAugmentEvaluation,
  MayhemPickAdvice,
  OfferedCard,
  PlayerGoldBreakdown,
  PurchaseKind,
  ScoredItemRecommendation,
  SellAdvice,
  SittingComponentKind,
  SittingComponentRecommendation,
  SummonerSpellCooldown,
  TeamGoldSummary,
} from "./decision-types";
export type {
  AugmentEntry,
  AugmentSynergy,
  BuildInsight,
  BuildChoice,
  BuildPage,
  ChampSelectBundle,
  ImportItemSetRequest,
  ImportRunesRequest,
  MetaBuildData,
  ResolvedCounter,
  ResolvedItemRef,
  RunePageRecommendation,
} from "./meta-types";

import type { OfferedCard } from "./decision-types";
import type { InGameTempo } from "./tempo-types";

export type AppPhase = "idle" | "client" | "champSelect" | "inGame";

export type GameMode =
  | "rankedSolo"
  | "rankedFlex"
  | "normalDraft"
  | "aram"
  | "aramMayhem";

export type MockScenarioId =
  | "idle"
  | "champSelectRanked"
  | "inGameRift"
  | "inGameAram"
  | "inGameMayhem";

export type EloBracket = "emeraldPlus" | "gold" | "allRanks";

export type DataSourceMode = "live" | "mock";

export type AiProvider = "off" | "geminiFlashLite" | "openAiCompatible" | "jev";

export type OverlayWidget = "goldDiff" | "objectives" | "items" | "summoners" | "mayhem";

export type OverlayInteractionMode = "locked" | "interactive" | "edit";

export type OverlayVisibilityState = "visible" | "preview" | "hidden" | "waitingForGameFocus";

export interface OverlayStatus {
  readonly visibility: OverlayVisibilityState;
  readonly mode: OverlayInteractionMode;
  readonly hotkeyError: string | null;
  readonly hoveredWidget: OverlayWidget | null;
}

export type SkillKey = "Q" | "W" | "E" | "R";

export type ItemSlot = "boots" | "slot1" | "slot2" | "slot3" | "slot4" | "slot5";

export type PoolRoleKey = "top" | "jungle" | "mid" | "bottom" | "support";

export interface DraftPick {
  readonly role: string;
  readonly champion: string;
  readonly isLocalPlayer: boolean;
}

export interface ChampSelectState {
  readonly localChampion: string;
  readonly localChampionId: number;
  readonly assignedRole: string;
  readonly detectedOpponent: string;
  readonly detectedOpponentId: number | null;
  readonly runePageName: string;
  readonly runesImported: boolean;
  readonly itemSetName: string;
  readonly itemSetImported: boolean;
  readonly allies: readonly DraftPick[];
  readonly enemies: readonly DraftPick[];
  readonly bans: readonly string[];
}

export interface ItemSnapshot {
  readonly id: number;
  readonly name: string;
  readonly totalGold: number;
}

export interface PlayerSnapshot {
  readonly champion: string;
  readonly team: string;
  readonly role: string;
  readonly level: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
  readonly creepScore: number;
  readonly summoners: readonly [string, string];
  readonly items: readonly ItemSnapshot[];
  readonly equippedGold: number;
  readonly isLocalPlayer: boolean;
  readonly keystoneRune: string | null;
  readonly secondaryRuneTree: string | null;
  readonly isDead: boolean;
  readonly respawnTimerSec: number;
}

export interface MatchEventsSummary {
  readonly allyKills: number;
  readonly enemyKills: number;
  readonly allyTurretsDestroyed: number;
  readonly enemyTurretsDestroyed: number;
  readonly allyDragons: number;
  readonly enemyDragons: number;
  readonly dragonSoul: string | null;
  readonly voidgrubsKilled: number;
  readonly heraldKilled: boolean;
  readonly baronsKilled: number;
  readonly lastEvent: string | null;
}

export interface ObjectiveTimerSnapshot {
  readonly name: string;
  readonly secondsUntilSpawn: number;
  readonly status: string;
}

export interface AramModifiersSnapshot {
  readonly dmgDealt: number;
  readonly dmgTaken: number;
  readonly healing: number;
  readonly shielding: number;
  readonly abilityHaste: number;
  readonly summonerHaste: number;
}

export interface AramBalanceModifiers {
  readonly dmgDealt: number;
  readonly dmgTaken: number;
  readonly healing: number;
  readonly shielding: number;
  readonly tenacity: number;
  readonly abilityHaste: number;
  readonly attackSpeed: number;
  readonly energyRegen: number;
  readonly summonerHaste: number;
}

export interface MayhemAugmentSnapshot {
  readonly id: string;
  readonly name: string;
  readonly tier: string;
  readonly summary: string;
}

export interface MayhemStateSnapshot {
  readonly pickedAugments: readonly MayhemAugmentSnapshot[];
  readonly offeredAugments: readonly MayhemAugmentSnapshot[];
  readonly rerollsRemaining: number;
  readonly cards: readonly OfferedCard[];
  readonly detectionNote: string | null;
}

export interface InGameState extends InGameTempo {
  readonly gameTimeSec: number;
  readonly activeChampion: string;
  readonly currentGold: number;
  readonly freeItemSlots: number;
  readonly atFountain: boolean;
  readonly isDead: boolean;
  readonly teamGoldDiff: number;
  readonly players: readonly PlayerSnapshot[];
  readonly objectives: readonly ObjectiveTimerSnapshot[];
  readonly eventsSummary: MatchEventsSummary;
  readonly aramModifiers: AramModifiersSnapshot | null;
  readonly mayhem: MayhemStateSnapshot | null;
}

export interface AppSnapshot {
  readonly phase: AppPhase;
  readonly gameMode: GameMode | null;
  readonly activeScenario: MockScenarioId;
  readonly isMock: boolean;
  readonly champSelect: ChampSelectState | null;
  readonly inGame: InGameState | null;
  readonly lastEventNote: string | null;
}

export interface WidgetLayout {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly opacity: number;
}

export interface ChampionPoolConfig {
  readonly top: readonly string[];
  readonly jungle: readonly string[];
  readonly mid: readonly string[];
  readonly bottom: readonly string[];
  readonly support: readonly string[];
}

export interface HotkeyConfig {
  readonly toggleOverlay: string;
  readonly editLayout: string;
  readonly interactiveUnlock: string;
}

export interface OverlayConfig {
  readonly opacity: number;
  readonly enabledWidgets: readonly OverlayWidget[];
  readonly soundAlerts: boolean;
  readonly widgets: Readonly<Record<OverlayWidget, WidgetLayout>>;
}

export interface AiConfig {
  readonly provider: AiProvider;
  readonly maxCallsPerGame: number;
  readonly model: string;
  readonly baseUrl: string;
}

export interface AppConfig {
  readonly eloBracket: EloBracket;
  readonly autostart: boolean;
  readonly autoHideMainOnGameStart: boolean;
  readonly autoCheckUpdates: boolean;
  readonly dataSource: DataSourceMode;
  readonly lcuLockfilePath: string;
  readonly championPool: ChampionPoolConfig;
  readonly hotkeys: HotkeyConfig;
  readonly overlay: OverlayConfig;
  readonly ai: AiConfig;
}

export interface UpdateInfo {
  readonly currentVersion: string;
  readonly version: string;
  readonly notes: string | null;
}

export interface UpdateProgress {
  readonly downloaded: number;
  readonly total: number | null;
}

export interface SecretStatus {
  readonly geminiConfigured: boolean;
  readonly geminiHint: string;
  readonly openAiConfigured: boolean;
  readonly openAiHint: string;
  readonly jevConfigured: boolean;
  readonly jevHint: string;
}

export interface DataSyncStatus {
  readonly patch: string;
  readonly locale: string;
  readonly complete: boolean;
  readonly source: "remoteSynced" | "patchCacheHit" | "offlineCacheFallback";
  readonly itemCount: number;
  readonly championCount: number;
  readonly augmentCount: number;
  readonly cachePath: string;
}
