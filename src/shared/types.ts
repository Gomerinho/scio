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
  readonly atakhanKilled: boolean;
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
}

export interface InGameState {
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

export interface HotkeyConfig {
  readonly toggleOverlay: string;
  readonly editLayout: string;
  readonly interactiveUnlock: string;
}

export type OverlayWidget = "goldDiff" | "objectives" | "items" | "summoners" | "mayhem";

export interface OverlayConfig {
  readonly opacity: number;
  readonly enabledWidgets: readonly OverlayWidget[];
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
  readonly dataSource: DataSourceMode;
  readonly lcuLockfilePath: string;
  readonly hotkeys: HotkeyConfig;
  readonly overlay: OverlayConfig;
  readonly ai: AiConfig;
}
