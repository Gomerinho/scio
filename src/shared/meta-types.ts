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
  readonly source: "composite" | "opGg" | "lolalytics" | "ugg" | "localPreset";
  readonly patch: string;
  readonly championId: number;
  readonly role: string;
  readonly elo: EloBracket;
  readonly opponentId: number | null;
  readonly baselineWinRate: number;
  readonly starterItems: readonly number[];
  readonly runePages: readonly RunePageRecommendation[];
  readonly skillPriority: readonly SkillKey[];
  readonly skillOrder: readonly SkillKey[];
  readonly summonerSpells: readonly [number, number] | null;
  readonly augmentSynergies: readonly AugmentSynergy[];
}

export interface ResolvedItemRef { readonly id: number; readonly name: string; readonly totalGold: number }

export type StatKind =
  | "attackDamage" | "abilityPower" | "adaptiveForce" | "health" | "healthRegen"
  | "armor" | "magicResist" | "attackSpeed" | "critChance" | "critDamage"
  | "abilityHaste" | "armorPen" | "magicPen" | "moveSpeed" | "mana" | "manaRegen"
  | "lifeSteal" | "omnivamp" | "healShieldPower" | "tenacity" | "range" | "gold";

export interface ItemCard {
  readonly name: string;
  readonly totalGold: number;
  readonly stats: readonly { readonly value: string; readonly label: string; readonly kind: StatKind | null }[];
  readonly effects: readonly { readonly name: string; readonly text: string; readonly active: boolean }[];
}

export interface BuildInsight { readonly style: string; readonly pros: readonly string[]; readonly cons: readonly string[] }
export interface PageAlternative { readonly item: ResolvedItemRef; readonly reason: string }
export interface PageSlot { readonly item: ResolvedItemRef; readonly alternatives: readonly PageAlternative[] }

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

export interface BuildChoice { readonly championId: number; readonly pageId: string | null; readonly targetItemId: number | null; readonly remembered: boolean }
export interface BuildPick { readonly championId: number; readonly opponentId: number | null; readonly aram: boolean; readonly pageId: string }

export interface ResolvedCounter {
  readonly championId: number;
  readonly championName: string;
  readonly winRate: number;
  readonly pickRate: number;
  readonly games: number;
  readonly score: number;
  readonly reasons: readonly string[];
}

export interface ChampSelectBundle {
  readonly meta: MetaBuildData;
  readonly resolvedRole: string;
  readonly opponentId: number | null;
  readonly opponentName: string;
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
}

interface ImportContext {
  readonly opponentOverride: string | null;
  readonly roleOverride: PoolRoleKey | null;
  readonly expectedChampionId: number | null;
}

export interface ImportItemSetRequest extends ImportContext { readonly pageId: string | null }
export interface ImportRunesRequest extends ImportContext { readonly page: RunePageRecommendation | null }
export interface DraftPick { readonly role: string; readonly champion: string; readonly isLocalPlayer: boolean }
export interface ImportedRunes { readonly championId: number; readonly opponentId: number | null; readonly perkIds: readonly number[] }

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
  readonly itemSetPageId: string | null;
  readonly allies: readonly DraftPick[];
  readonly enemies: readonly DraftPick[];
  readonly bans: readonly string[];
  readonly bench: readonly number[];
  readonly spells: readonly [number, number];
  readonly launchImminent: boolean;
  readonly importedRunes: ImportedRunes | null;
}

export interface AdaptedRunePage { readonly page: RunePageRecommendation; readonly adaptations: readonly string[] }

export interface BenchPick {
  readonly championId: number;
  readonly championName: string;
  readonly winRate: number | null;
  readonly games: number;
  readonly modifiers: AramBalanceModifiers;
  readonly score: number;
  readonly reasons: readonly string[];
  readonly isCurrent: boolean;
}

export interface PoolPick {
  readonly championId: number;
  readonly championName: string;
  readonly score: number;
  readonly baselineWinRate: number | null;
  readonly matchupWinRate: number | null;
  readonly reasons: readonly string[];
  readonly isCurrent: boolean;
}

export interface BanSuggestion {
  readonly championId: number;
  readonly championName: string;
  readonly score: number;
  readonly worstWinRate: number;
  readonly threatened: readonly string[];
}

export interface DraftCoach {
  readonly bench: readonly BenchPick[];
  readonly pool: readonly PoolPick[];
  readonly bans: readonly BanSuggestion[];
  readonly missing: readonly string[];
}

export type ExploreRole = PoolRoleKey | "aram" | "aramMayhem";
export type TierLetter = "S" | "A" | "B" | "C" | "D";

export interface RoleStanding {
  readonly role: ExploreRole;
  readonly tier: TierLetter | null;
  readonly rank: number | null;
  readonly games: number;
}
export interface IndexedChampion { readonly name: string; readonly standings: readonly RoleStanding[] }

export interface ExploreResult {
  readonly champion: string;
  readonly championId: number;
  readonly opponent: string | null;
  readonly opponentId: number | null;
  readonly role: ExploreRole;
  readonly measured: boolean;
  readonly winRate: number;
  readonly games: number;
  readonly tier: TierLetter | null;
  readonly tierRank: number | null;
  readonly matchupBuild: boolean;
  readonly buildPages: readonly BuildPage[];
  readonly baseSpells: readonly [number, number] | null;
  readonly runePages: readonly AdaptedRunePage[];
  readonly skillPriority: readonly SkillKey[];
  readonly skillOrder: readonly SkillKey[];
  readonly matchups: readonly ResolvedCounter[];
  readonly augments: readonly AugmentSynergy[];
  readonly aramModifiers: AramBalanceModifiers | null;
}
