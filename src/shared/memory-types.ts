import type { GameMode, PoolRoleKey } from "./types";

export type MatchOutcome = "win" | "loss" | "unknown";

export interface GoldPoint {
  readonly sec: number;
  readonly diff: number;
}

export interface Purchase {
  readonly sec: number;
  readonly itemId: number;
  readonly name: string;
  readonly recommended: boolean | null;
}

export interface MatchRecord {
  readonly id: number;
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
  };
  readonly lesson: string | null;
}

export interface CurveMark {
  readonly sec: number;
  readonly label: string;
  readonly ally: boolean;
}

export interface Finding {
  readonly kind: "idleGold" | "lateBuffer" | "purchases" | "goldSwing" | "peakLead";
  readonly text: string;
  readonly advice: string;
}

export interface MatchDebrief {
  readonly record: MatchRecord;
  readonly marks: readonly CurveMark[];
  readonly findings: readonly Finding[];
}

export interface WinRate {
  readonly champion: string;
  readonly subject: string;
  readonly games: number;
  readonly wins: number;
}

export interface PlanStats {
  readonly followedGames: number;
  readonly followedWins: number;
  readonly ignoredGames: number;
  readonly ignoredWins: number;
}

export interface StatGroup {
  readonly champions: readonly WinRate[];
  readonly matchups: readonly WinRate[];
  readonly pages: readonly WinRate[];
  readonly augments: readonly WinRate[];
  readonly plan: PlanStats;
}

export interface PersonalStats {
  readonly rift: StatGroup;
  readonly aram: StatGroup;
}

export interface PoolSuggestion {
  readonly role: PoolRoleKey;
  readonly champion: string;
  readonly games: number;
  readonly wins: number;
}
