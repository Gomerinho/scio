import type { AramBalanceModifiers, EloBracket, ItemSlot, SkillKey } from "./types";

export interface PlayerGoldBreakdown {
  readonly champion: string;
  readonly team: string;
  readonly role: string;
  readonly isAlly: boolean;
  readonly equippedGold: number;
  readonly estimatedUnspentGold: number;
  readonly unspentAlert: boolean;
}

export interface LaneGoldDiff {
  readonly localChampion: string;
  readonly opponentChampion: string;
  readonly role: string;
  readonly localEquippedGold: number;
  readonly opponentEquippedGold: number;
  readonly diff: number;
}

export interface TeamGoldSummary {
  readonly alliesEquippedGold: number;
  readonly enemiesEquippedGold: number;
  readonly teamGoldDiff: number;
  readonly laneDiff: LaneGoldDiff | null;
  readonly players: readonly PlayerGoldBreakdown[];
}

export interface DamageProfile {
  readonly physical: number;
  readonly magic: number;
  readonly trueDmg: number;
}

export interface EnemyThreatSummary {
  readonly champion: string;
  readonly role: string;
  readonly level: number;
  readonly kills: number;
  readonly deaths: number;
  readonly assists: number;
  readonly equippedGold: number;
  readonly threatScore: number;
  readonly threatWeight: number;
  readonly damageProfile: DamageProfile;
  readonly tags: readonly string[];
}

export interface EnemyThreatProfile {
  readonly magicShare: number;
  readonly physicalShare: number;
  readonly trueShare: number;
  readonly burstAd: number;
  readonly burstAp: number;
  readonly critDps: number;
  readonly hpStacking: number;
  readonly armorStacking: number;
  readonly mrStacking: number;
  readonly healing: number;
  readonly shielding: number;
  readonly hardCc: number;
  readonly suppression: number;
  readonly poke: number;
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
  readonly coreWrScore: number;
  readonly threatMatchScore: number;
  readonly progressBonus: number;
  readonly slotWinRate: number | null;
  readonly shortReason: string;
  readonly detailedReason: string;
}

export type SittingComponentKind =
  | "antiHeal"
  | "hexdrinker"
  | "seekersArmguard"
  | "quicksilverSash"
  | "earlyMana";

export interface SittingComponentRecommendation {
  readonly kind: SittingComponentKind;
  readonly itemId: number;
  readonly name: string;
  readonly remainingCost: number;
  readonly priority: number;
  readonly shortReason: string;
  readonly upgradesInto: number | null;
}

export interface ItemizationAdvice {
  readonly targetSlot: ItemSlot;
  readonly recommendedItems: readonly ScoredItemRecommendation[];
  readonly bootsRecommendation: ScoredItemRecommendation | null;
  readonly bootsCandidates: readonly ScoredItemRecommendation[];
  readonly sittingComponents: readonly SittingComponentRecommendation[];
}

export interface ComponentPriorityStep {
  readonly itemId: number;
  readonly name: string;
  readonly totalGold: number;
  readonly remainingCost: number;
  readonly score: number;
  readonly reason: string;
  readonly subComponents: readonly ComponentPriorityStep[];
}

export interface ComponentOrderPlan {
  readonly targetItemId: number;
  readonly targetName: string;
  readonly totalRemainingCost: number;
  readonly combineCost: number;
  readonly steps: readonly ComponentPriorityStep[];
}

export type PurchaseKind =
  | "itemCompletion"
  | "sittingComponent"
  | "epicComponent"
  | "basicComponent"
  | "boots"
  | "controlWard";

export interface BasketItem {
  readonly itemId: number;
  readonly name: string;
  readonly cost: number;
  readonly kind: PurchaseKind;
  readonly slotDelta: number;
  readonly reason: string;
}

export interface BackBasket {
  readonly targetItemId: number;
  readonly targetName: string;
  readonly startingGold: number;
  readonly spentGold: number;
  readonly remainingGold: number;
  readonly freeSlotsBefore: number;
  readonly freeSlotsAfter: number;
  readonly items: readonly BasketItem[];
}

export interface SummonerSpellCooldown {
  readonly name: string;
  readonly baseCooldownSec: number;
  readonly realCooldownSec: number;
}

export interface EnemySummonerCooldowns {
  readonly champion: string;
  readonly role: string;
  readonly hasLucidityBoots: boolean;
  readonly hasCosmicInsight: boolean;
  readonly aramHaste: number;
  readonly totalSummonerHaste: number;
  readonly spells: readonly [SummonerSpellCooldown, SummonerSpellCooldown];
}

export interface MayhemAugmentEvaluation {
  readonly id: string;
  readonly name: string;
  readonly rarity: string;
  readonly tier: string;
  readonly score: number;
  readonly reason: string;
}

export interface MayhemPickAdvice {
  readonly evaluations: readonly MayhemAugmentEvaluation[];
  readonly bestIndex: number | null;
  readonly shouldReroll: boolean;
  readonly rerollReason: string;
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
}

export interface RunePageRecommendation {
  readonly name: string;
  readonly primaryStyleId: number;
  readonly subStyleId: number;
  readonly selectedPerkIds: readonly number[];
  readonly statShardIds: readonly number[];
  readonly winRate: number;
  readonly pickRate: number;
  readonly matchupSpecific: boolean;
}

export interface AugmentSynergy {
  readonly augmentId: number | null;
  readonly apiName: string;
  readonly name: string;
  readonly tier: string;
  readonly synergyScore: number;
  readonly reason: string;
}

export interface MetaBuildData {
  readonly source: "composite" | "opGg" | "lolalytics" | "lcuFallback" | "localPreset";
  readonly patch: string;
  readonly championId: number;
  readonly role: string;
  readonly elo: EloBracket;
  readonly opponentId: number | null;
  readonly baselineWinRate: number;
  readonly starterItems: readonly number[];
  readonly coreItems: readonly number[];
  readonly runePage: RunePageRecommendation | null;
  readonly skillPriority: readonly SkillKey[];
  readonly skillOrder: readonly SkillKey[];
  readonly summonerSpells: readonly [number, number] | null;
  readonly augmentSynergies: readonly AugmentSynergy[];
}

export interface ResolvedItemRef {
  readonly id: number;
  readonly name: string;
  readonly totalGold: number;
}

export interface ResolvedCounter {
  readonly championId: number;
  readonly championName: string;
  readonly winRate: number;
  readonly games: number;
  readonly inPool: boolean;
}

export interface ChampSelectBundle {
  readonly meta: MetaBuildData;
  readonly opponentId: number | null;
  readonly opponentName: string;
  readonly opponentOverridden: boolean;
  readonly starterItems: readonly ResolvedItemRef[];
  readonly coreItems: readonly ResolvedItemRef[];
  readonly bootsItems: readonly ResolvedItemRef[];
  readonly counters: readonly ResolvedCounter[];
  readonly aramModifiers: AramBalanceModifiers | null;
}

export interface AugmentEntry {
  readonly id: number;
  readonly apiName: string;
  readonly name: string;
  readonly rarity: "silver" | "gold" | "prismatic";
  readonly description: string;
  readonly tags: readonly string[];
  readonly isAramMayhem: boolean;
}
