import type { AiProvider, GameMode, OverlayWidget, PoolRoleKey, SkillKey } from "./types";

export type FocusPriority = "other" | "itemThreat" | "spikeOrBack" | "objectiveWindow" | "immediateDanger";
export type MatchOutcome = "win" | "loss" | "unknown";
export type RankTier = "iron" | "bronze" | "silver" | "gold" | "platinum" | "emerald" | "diamond";
export type LadderTier = RankTier | "master" | "grandmaster" | "challenger";
export type LevelRank = Extract<RankTier, "gold" | "platinum" | "emerald" | "diamond">;
export type MeasureKind = "kda" | "teamfight" | "farm" | "lane" | "vision" | "damage";
export type Verdict = "below" | "within" | "above";
export type AdviceSource = "geminiFlashLite" | "openAiCompatible" | "jev" | "localHeuristic" | "mock";
export type AugmentDecisionChoice = "augment1" | "augment2" | "augment3" | "reroll";

export interface GoldPoint { readonly sec: number; readonly diff: number }
export interface Purchase { readonly sec: number; readonly itemId: number; readonly name: string; readonly recommended: boolean | null }
export interface DeathMark { readonly sec: number; readonly gold: number }
export interface CurveMark { readonly sec: number; readonly label: string; readonly ally: boolean }
export type FindingKind = "idleGold" | "lateBuffer" | "purchases" | "gearLost" | "gearWon";
export interface Finding {
  readonly kind: FindingKind;
  readonly text: string;
  readonly advice: string;
}

export interface ScoreLine {
  readonly championId: number;
  readonly champion: string;
  readonly name: string;
  readonly ally: boolean;
  readonly local: boolean;
  readonly level: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
  readonly creepScore: number;
  readonly damageToChampions: number;
  readonly gold: number;
  readonly visionScore: number;
  readonly items: readonly number[];
  readonly rank: Rank | null;
  readonly rankRead: boolean;
  readonly party: Grouping | null;
  readonly riotId: string;
}

export interface ScoreReason {
  readonly kind: "kills" | "deaths" | "damage" | "damageAndHealing" | "protection" | "gold" | "objectives" | "vision";
  readonly good: boolean;
  readonly value: number;
  readonly expected: number;
}

export interface PlayerScore {
  readonly value: number;
  readonly place: number;
  readonly reasons: readonly ScoreReason[];
}

export interface MatchRecord {
  readonly id: number;
  readonly gameId: number | null;
  readonly mode: GameMode;
  readonly endedAtMs: number;
  readonly champion: string;
  readonly role: string;
  readonly opponent: string | null;
  readonly outcome: MatchOutcome;
  readonly durationSec: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
  readonly creepScore: number;
  readonly page: string | null;
  readonly augments: readonly string[];
  readonly timeline: {
    readonly gold: readonly GoldPoint[];
    readonly purchases: readonly Purchase[];
    readonly deaths: readonly DeathMark[];
    readonly scoreboard: readonly ScoreLine[];
  };
  readonly lesson: string | null;
}

export interface Measure {
  readonly kind: MeasureKind;
  readonly verdict: Verdict;
  readonly label: string;
  readonly value: string;
  readonly reference: string;
  readonly detail: string;
  readonly advice: string;
  readonly scale: {
    readonly ticks: readonly [string, string, string];
    readonly origin: number;
    readonly value: number;
    readonly low: number;
    readonly median: number;
    readonly high: number;
  };
}

export interface RankLevel { readonly rank: LevelRank; readonly title: string; readonly measures: readonly Measure[] }
export interface GearStory {
  readonly title: string;
  readonly detail: string;
  readonly conclusive: boolean;
  readonly ahead: boolean;
  readonly splitSec: number | null;
  readonly cause: CurveMark | null;
}
export interface MatchDebrief {
  readonly record: MatchRecord;
  readonly marks: readonly CurveMark[];
  readonly gear: GearStory | null;
  readonly findings: readonly Finding[];
  readonly levels: readonly RankLevel[];
  readonly scores: readonly (PlayerScore | null)[];
}

export interface WinRate {
  readonly champion: string;
  readonly subject: string;
  readonly games: number;
  readonly wins: number;
  readonly lowPct: number;
  readonly highPct: number;
}
export interface PlanStats {
  readonly followedGames: number;
  readonly followedWins: number;
  readonly ignoredGames: number;
  readonly ignoredWins: number;
  readonly clear: boolean;
}
export interface StatGroup {
  readonly champions: readonly WinRate[];
  readonly matchups: readonly WinRate[];
  readonly opponents: readonly WinRate[];
  readonly pages: readonly WinRate[];
  readonly augments: readonly WinRate[];
  readonly plan: PlanStats;
}
export interface PersonalStats { readonly rift: StatGroup; readonly aram: StatGroup }
export interface BuildPath { readonly items: readonly number[]; readonly names: readonly string[]; readonly games: number; readonly wins: number }
export interface ChampionBuilds { readonly champion: string; readonly games: number; readonly wins: number; readonly best: BuildPath | null }
export interface WinningDetour { readonly champion: string; readonly itemId: number; readonly item: string; readonly games: number; readonly wins: number }
export interface FirstItem { readonly itemId: number; readonly item: string; readonly sec: number; readonly averageSec: number | null }
export interface BuildReview {
  readonly matchId: number | null;
  readonly champions: readonly ChampionBuilds[];
  readonly detour: WinningDetour | null;
  readonly milestones: readonly Purchase[];
  readonly firstItem: FirstItem | null;
}
export interface PoolSuggestion { readonly role: PoolRoleKey; readonly champion: string; readonly games: number; readonly wins: number }

export interface MatchAdvice {
  readonly source: AdviceSource;
  readonly bestNextItemId: number;
  readonly bestNextItemName: string;
  readonly confidence: number;
  readonly microReason: string;
  readonly winConditionLabel: string;
  readonly focusPriority: string | null;
  readonly meetsConfidenceThreshold: boolean;
}
export interface AugmentScoreAdvice { readonly augmentId: string; readonly name: string; readonly score: number; readonly microReason: string }
export interface AugmentAdvice {
  readonly source: AdviceSource;
  readonly decision: AugmentDecisionChoice;
  readonly recommendedIndex: number | null;
  readonly confidence: number;
  readonly microReason: string;
  readonly scores: readonly AugmentScoreAdvice[];
}
export interface AiBudgetStatus {
  readonly provider: AiProvider;
  readonly configured: boolean;
  readonly callsUsed: number;
  readonly maxCalls: number;
  readonly augmentCallsUsed: number;
  readonly fallbackReason: string | null;
}
export interface MatchAdviceEnvelope { readonly advice: MatchAdvice; readonly budget: AiBudgetStatus }
export interface AugmentAdviceEnvelope { readonly advice: AugmentAdvice; readonly budget: AiBudgetStatus }
export interface SummonerSpellCooldown { readonly name: string; readonly realCooldownSec: number }
export interface EnemySummonerCooldowns {
  readonly champion: string;
  readonly role: string;
  readonly hasLucidityBoots: boolean;
  readonly hasCosmicInsight: boolean;
  readonly totalSummonerHaste: number;
  readonly spells: readonly [SummonerSpellCooldown, SummonerSpellCooldown];
}
export interface MayhemAugmentEvaluation {
  readonly id: string;
  readonly name: string;
  readonly rarity: string;
  readonly tier: string;
  readonly score: number;
  readonly rank: number | null;
  readonly reason: string;
}
export interface MayhemPickAdvice {
  readonly evaluations: readonly MayhemAugmentEvaluation[];
  readonly bestIndex: number | null;
  readonly shouldReroll: boolean;
  readonly rerollIndices: readonly number[];
  readonly rerollReason: string;
}
export interface BackWindow { readonly itemId: number; readonly itemName: string; readonly objective: string; readonly seconds: number }
export interface FocusCue {
  readonly widget: OverlayWidget;
  readonly priority: FocusPriority;
  readonly textKey: string;
  readonly args: Readonly<Record<string, string>>;
  readonly expiresAtSec: number;
}
export interface SkillStep { readonly level: number; readonly key: SkillKey }

export interface Rank {
  readonly tier: LadderTier;
  readonly division: number | null;
  readonly lp: number;
  readonly wins: number;
  readonly losses: number;
}

export interface ProfileGame {
  readonly gameId: number;
  readonly endedAtMs: number;
  readonly mode: GameMode;
  readonly champion: string;
  readonly outcome: MatchOutcome;
  readonly durationSec: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
}

export interface PlayerProfile {
  readonly riotId: string;
  readonly solo: Rank | null;
  readonly flex: Rank | null;
  readonly games: readonly ProfileGame[];
}

export interface Party { readonly id: number; readonly size: number }
export type Grouping = Party | "alone";

export interface LobbySeat {
  readonly riotId: string;
  readonly championId: number;
  readonly champion: string;
  readonly rank: Rank | null;
  readonly rankRead: boolean;
  readonly party: Grouping | null;
  readonly local: boolean;
}

export interface Lobby {
  readonly gameId: number;
  readonly allies: readonly LobbySeat[];
  readonly enemies: readonly LobbySeat[];
}
