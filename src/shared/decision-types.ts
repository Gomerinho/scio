import type { BuildPage, ItemSlot, OverlayWidget, SkillKey } from "./types";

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

export interface SellAdvice {
  readonly itemId: number;
  readonly name: string;
  readonly sellGold: number;
  readonly replacement: {
    readonly itemId: number;
    readonly name: string;
    readonly netCost: number;
    readonly missingGold: number;
  } | null;
  readonly reason: string;
}

export interface PlannedItem {
  readonly itemId: number;
  readonly name: string;
}

export interface EnemyCounters {
  readonly champion: string;
  readonly items: readonly PlannedItem[];
}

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
  readonly rank: number | null;
  readonly reason: string;
}

export interface OfferedCard {
  readonly centerPermille: number;
  readonly widthPermille: number;
  readonly rerollAvailable: boolean;
}

export interface MayhemPickAdvice {
  readonly evaluations: readonly MayhemAugmentEvaluation[];
  readonly bestIndex: number | null;
  readonly shouldReroll: boolean;
  readonly rerollIndices: readonly number[];
  readonly rerollReason: string;
}

export interface BackWindow {
  readonly itemId: number;
  readonly itemName: string;
  readonly objective: string;
  readonly seconds: number;
}

export type FocusPriority =
  | "other"
  | "itemThreat"
  | "spikeOrBack"
  | "objectiveWindow"
  | "immediateDanger";

export interface FocusCue {
  readonly widget: OverlayWidget;
  readonly priority: FocusPriority;
  readonly textKey: string;
  readonly args: Readonly<Record<string, string>>;
  readonly expiresAtSec: number;
}

export interface SkillStep {
  readonly level: number;
  readonly key: SkillKey;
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
