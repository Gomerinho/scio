import type { RunePageRecommendation } from "./meta-types";
import type { AramBalanceModifiers } from "./types";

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
  readonly bench: readonly number[];
  readonly spells: readonly [number, number];
  readonly launchImminent: boolean;
  readonly importedRunes: ImportedRunes | null;
}

export interface ImportedRunes {
  readonly championId: number;
  readonly opponentId: number | null;
  readonly pageName: string;
  readonly perkIds: readonly number[];
}

export interface AdaptedRunePage {
  readonly page: RunePageRecommendation;
  readonly adaptations: readonly string[];
}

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
