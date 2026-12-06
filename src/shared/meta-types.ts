import type { AdaptedRunePage } from "./draft-types";
import type { AramBalanceModifiers, EloBracket, PoolRoleKey, SkillKey } from "./types";

export interface RunePageRecommendation {
  readonly name: string;
  readonly primaryStyleId: number;
  readonly subStyleId: number;
  readonly selectedPerkIds: readonly number[];
  readonly statShardIds: readonly number[];
  readonly winRate: number;
  readonly pickRate: number;
  readonly games: number;
  readonly score: number;
  readonly matchupSpecific: boolean;
}

export interface AugmentSynergy {
  readonly augmentId: number | null;
  readonly apiName: string;
  readonly name: string;
  readonly rarity: AugmentEntry["rarity"] | null;
  readonly rank: number | null;
  readonly tier: string;
  readonly synergyScore: number;
  readonly pickRate: number;
  readonly winRate: number | null;
  readonly reason: string;
}

export interface MetaBuildData {
  readonly source: "composite" | "opGg" | "lolalytics" | "ugg" | "lcuFallback" | "localPreset";
  readonly patch: string;
  readonly championId: number;
  readonly role: string;
  readonly elo: EloBracket;
  readonly opponentId: number | null;
  readonly baselineWinRate: number;
  readonly starterItems: readonly number[];
  readonly coreItems: readonly number[];
  readonly runePage: RunePageRecommendation | null;
  readonly runePages: readonly RunePageRecommendation[];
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

export type StatKind =
  | "attackDamage"
  | "abilityPower"
  | "adaptiveForce"
  | "health"
  | "healthRegen"
  | "armor"
  | "magicResist"
  | "attackSpeed"
  | "critChance"
  | "critDamage"
  | "abilityHaste"
  | "armorPen"
  | "magicPen"
  | "moveSpeed"
  | "mana"
  | "manaRegen"
  | "lifeSteal"
  | "omnivamp"
  | "healShieldPower"
  | "tenacity"
  | "range"
  | "gold";

export interface ItemCard {
  readonly name: string;
  readonly totalGold: number;
  readonly stats: readonly { readonly value: string; readonly label: string; readonly kind: StatKind | null }[];
  readonly effects: readonly { readonly name: string; readonly text: string; readonly active: boolean }[];
}

export interface BuildInsight {
  readonly style: string;
  readonly signatureItems: readonly string[];
  readonly pros: readonly string[];
  readonly cons: readonly string[];
}

export interface PageAlternative {
  readonly item: ResolvedItemRef;
  readonly reason: string;
}

export interface PageSlot {
  readonly item: ResolvedItemRef;
  readonly alternatives: readonly PageAlternative[];
}

export interface BuildPage {
  readonly id: string;
  readonly name: string;
  readonly winRate: number;
  readonly pickRate: number;
  readonly games: number;
  readonly starterItems: readonly ResolvedItemRef[];
  readonly boots: PageSlot | null;
  readonly items: readonly PageSlot[];
  readonly summonerSpells: readonly [number, number] | null;
  readonly insight: BuildInsight;
}

export interface BuildChoice {
  readonly championId: number;
  readonly pageId: string | null;
  readonly targetItemId: number | null;
}

export interface ResolvedCounter {
  readonly championId: number;
  readonly championName: string;
  readonly winRate: number;
  readonly pickRate: number;
  readonly games: number;
  readonly score: number;
  readonly inPool: boolean;
}

export interface ChampSelectBundle {
  readonly meta: MetaBuildData;
  readonly resolvedRole: string;
  readonly roleOverridden: boolean;
  readonly opponentId: number | null;
  readonly opponentName: string;
  readonly opponentOverridden: boolean;
  readonly starterItems: readonly ResolvedItemRef[];
  readonly buildPages: readonly BuildPage[];
  readonly counters: readonly ResolvedCounter[];
  readonly aramModifiers: AramBalanceModifiers | null;
  readonly runePages: readonly AdaptedRunePage[];
  readonly launchChecks: readonly string[];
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

export interface ImportItemSetRequest {
  readonly pageId: string | null;
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly expectedChampionId: number | null;
}

export interface ImportRunesRequest {
  readonly page: RunePageRecommendation | null;
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly expectedChampionId: number | null;
}
