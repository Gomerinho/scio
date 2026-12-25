export type * from "./memory-types";
export type * from "./meta-types";

import type { BackWindow, EnemySummonerCooldowns, FocusCue, MayhemPickAdvice, SkillStep } from "./memory-types";
import type { BuildPage, BuildPick, ChampSelectState } from "./meta-types";

export type AppPhase = "idle" | "client" | "champSelect" | "inGame";
export type GameMode = "rankedSolo" | "rankedFlex" | "normalDraft" | "aram" | "aramMayhem";
export type MockScenarioId = "idle" | "champSelectRanked" | "champSelectAram" | "inGameRift" | "inGameAram" | "inGameMayhem";
export type EloBracket = "emeraldPlus" | "gold" | "allRanks";
export type Language = "fr" | "en";
export type FlashKey = "d" | "f";
export type DataSourceMode = "live" | "mock";
export type AiProvider = "off" | "geminiFlashLite" | "openAiCompatible" | "jev";
export type OverlayWidget = "goldDiff" | "objectives" | "items" | "summoners" | "mayhem";
export type OverlayInteractionMode = "locked" | "interactive" | "edit";
export type OverlayVisibilityState = "visible" | "preview" | "hidden" | "waitingForGameFocus";
export type SkillKey = "Q" | "W" | "E" | "R";
export type ItemSlot = "boots" | "slot1" | "slot2" | "slot3" | "slot4" | "slot5";
export type PoolRoleKey = "top" | "jungle" | "mid" | "bottom" | "support";
export type PurchaseKind = "itemCompletion" | "sittingComponent" | "epicComponent" | "basicComponent" | "boots" | "controlWard";
export type EnemySpikeEffect = "legendary" | "stasis" | "cleanse" | "antiHeal";
export type ActiveTimerKind = "inhibitor" | "baron" | "elder";

export interface OverlayStatus {
  readonly visibility: OverlayVisibilityState;
  readonly mode: OverlayInteractionMode;
  readonly hotkeyError: string | null;
  readonly hoveredWidget: OverlayWidget | null;
}

export interface WidgetLayout { readonly x: number; readonly y: number; readonly width: number; readonly opacity: number }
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
  readonly flashTimers: boolean;
}
export interface ModeLayout {
  readonly enabledWidgets: readonly OverlayWidget[];
  readonly widgets: Readonly<Record<OverlayWidget, WidgetLayout>>;
}
export interface OverlayConfig extends ModeLayout {
  readonly opacity: number;
  readonly soundAlerts: boolean;
  readonly adaptiveHud: boolean;
  readonly aram: ModeLayout;
}
export interface AiConfig {
  readonly provider: AiProvider;
  readonly maxCallsPerGame: number;
  readonly model: string;
  readonly baseUrl: string;
}
export interface AppConfig {
  readonly language: Language;
  readonly eloBracket: EloBracket;
  readonly autostart: boolean;
  readonly autoHideMainOnGameStart: boolean;
  readonly autoCheckUpdates: boolean;
  readonly dataSource: DataSourceMode;
  readonly flashKey: FlashKey;
  readonly lcuLockfilePath: string;
  readonly championPool: ChampionPoolConfig;
  readonly buildPicks: readonly BuildPick[];
  readonly hotkeys: HotkeyConfig;
  readonly overlay: OverlayConfig;
  readonly ai: AiConfig;
}

export interface SkillRanks { readonly q: number; readonly w: number; readonly e: number; readonly r: number }
export interface ActiveTimerSnapshot {
  readonly kind: ActiveTimerKind;
  readonly label: string;
  readonly favorsAlly: boolean;
  readonly secondsRemaining: number;
}
export type EnemySpike =
  | { readonly kind: "level"; readonly level: number }
  | { readonly kind: "item"; readonly itemId: number; readonly name: string; readonly effect: EnemySpikeEffect };
export interface EnemySpikeAlert { readonly champion: string; readonly spike: EnemySpike; readonly expiresAtSec: number }
export interface ItemSnapshot { readonly id: number; readonly name: string; readonly totalGold: number }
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
}
export interface ObjectiveTimerSnapshot { readonly name: string; readonly secondsUntilSpawn: number; readonly status: string }
export interface AramModifiersSnapshot {
  readonly dmgDealt: number;
  readonly dmgTaken: number;
  readonly healing: number;
  readonly shielding: number;
  readonly abilityHaste: number;
  readonly summonerHaste: number;
}
export interface AramBalanceModifiers extends AramModifiersSnapshot { readonly tenacity: number; readonly attackSpeed: number }
export interface MayhemAugmentSnapshot { readonly id: string; readonly name: string; readonly tier: string; readonly summary: string }
export interface OfferedCard { readonly centerPermille: number; readonly widthPermille: number; readonly rerollAvailable: boolean }
export interface MayhemStateSnapshot {
  readonly pickedAugments: readonly MayhemAugmentSnapshot[];
  readonly offeredAugments: readonly MayhemAugmentSnapshot[];
  readonly rerollsRemaining: number;
  readonly cards: readonly OfferedCard[];
  readonly detectionNote: string | null;
}
export interface InGameState {
  readonly skillRanks: SkillRanks | null;
  readonly activeTimers: readonly ActiveTimerSnapshot[];
  readonly spikeAlerts: readonly EnemySpikeAlert[];
  readonly gameTimeSec: number;
  readonly activeChampion: string;
  readonly currentGold: number;
  readonly freeItemSlots: number;
  readonly atFountain: boolean;
  readonly inCombat: boolean;
  readonly isDead: boolean;
  readonly teamGoldDiff: number;
  readonly players: readonly PlayerSnapshot[];
  readonly objectives: readonly ObjectiveTimerSnapshot[];
  readonly aramModifiers: AramModifiersSnapshot | null;
  readonly mayhem: MayhemStateSnapshot | null;
  readonly runePerkIds: readonly number[];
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
export interface UpdateInfo { readonly currentVersion: string; readonly version: string }
export interface UpdateProgress { readonly downloaded: number; readonly total: number | null }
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
  readonly source: "remoteSynced" | "patchCacheHit" | "offlineCacheFallback";
  readonly itemCount: number;
  readonly augmentCount: number;
}

export interface PlayerGoldBreakdown {
  readonly champion: string;
  readonly team: string;
  readonly role: string;
  readonly isAlly: boolean;
  readonly equippedGold: number;
  readonly unspentAlert: boolean;
}
export interface LaneGoldDiff { readonly localChampion: string; readonly opponentChampion: string; readonly role: string; readonly diff: number }
export interface TeamGoldSummary {
  readonly teamGoldDiff: number;
  readonly laneDiff: LaneGoldDiff | null;
  readonly players: readonly PlayerGoldBreakdown[];
}
export interface EnemyThreatSummary {
  readonly champion: string;
  readonly role: string;
  readonly level: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
  readonly equippedGold: number;
  readonly tags: readonly string[];
}
export interface EnemyThreatProfile {
  readonly magicShare: number;
  readonly physicalShare: number;
  readonly trueShare: number;
  readonly armorStacking: number;
  readonly mrStacking: number;
  readonly healing: number;
  readonly shielding: number;
  readonly primaryThreat: EnemyThreatSummary | null;
  readonly secondaryThreat: EnemyThreatSummary | null;
  readonly enemies: readonly EnemyThreatSummary[];
  readonly alerts: readonly string[];
}
export interface ScoredItemRecommendation {
  readonly itemId: number;
  readonly name: string;
  readonly totalGold: number;
  readonly remainingCost: number;
  readonly score: number;
  readonly slotWinRate: number | null;
  readonly shortReason: string;
}
export type SittingComponentKind = "antiHeal" | "hexdrinker" | "seekersArmguard" | "quicksilverSash" | "earlyMana";
export interface SittingComponentRecommendation {
  readonly kind: SittingComponentKind;
  readonly itemId: number;
  readonly name: string;
  readonly remainingCost: number;
  readonly priority: number;
  readonly shortReason: string;
}
export interface SellAdvice {
  readonly itemId: number;
  readonly name: string;
  readonly sellGold: number;
  readonly replacement: { readonly itemId: number; readonly name: string; readonly netCost: number; readonly missingGold: number } | null;
  readonly reason: string;
}
export interface PlannedItem { readonly itemId: number; readonly name: string }
export interface EnemyCounters { readonly champion: string; readonly items: readonly PlannedItem[] }
export interface ItemizationAdvice {
  readonly targetSlot: ItemSlot;
  readonly plannedItem: PlannedItem | null;
  readonly recommendedItems: readonly ScoredItemRecommendation[];
  readonly bootsRecommendation: ScoredItemRecommendation | null;
  readonly bootsCandidates: readonly ScoredItemRecommendation[];
  readonly bootsDue: boolean;
  readonly sittingComponents: readonly SittingComponentRecommendation[];
  readonly sellAdvice: SellAdvice | null;
  readonly combatSummary: string | null;
  readonly enemyCounters: readonly EnemyCounters[];
}
export interface ComponentPriorityStep {
  readonly itemId: number;
  readonly name: string;
  readonly totalGold: number;
  readonly remainingCost: number;
  readonly score: number;
  readonly reason: string;
}
export interface ComponentOrderPlan {
  readonly targetItemId: number;
  readonly targetName: string;
  readonly totalRemainingCost: number;
  readonly combineCost: number;
  readonly steps: readonly ComponentPriorityStep[];
}
export interface BasketItem { readonly itemId: number; readonly name: string; readonly cost: number; readonly kind: PurchaseKind; readonly reason: string }
export interface BackBasket {
  readonly targetItemId: number;
  readonly targetName: string;
  readonly startingGold: number;
  readonly remainingGold: number;
  readonly items: readonly BasketItem[];
}
export interface MatchDecision {
  readonly gold: TeamGoldSummary;
  readonly threat: EnemyThreatProfile;
  readonly itemization: ItemizationAdvice;
  readonly componentOrder: ComponentOrderPlan | null;
  readonly backBasket: BackBasket | null;
  readonly enemySummoners: readonly EnemySummonerCooldowns[];
  readonly skillPriority: readonly SkillKey[];
  readonly skillOrder: readonly SkillKey[];
  readonly mayhemAdvice: MayhemPickAdvice | null;
  readonly buildPages: readonly BuildPage[];
  readonly activePageId: string | null;
  readonly targetItemId: number | null;
  readonly backWindow: BackWindow | null;
  readonly spikeReady: boolean;
  readonly skillUp: SkillKey | null;
  readonly upcomingSkills: readonly SkillStep[];
  readonly laneWinRate: number | null;
  readonly focus: FocusCue | null;
}
