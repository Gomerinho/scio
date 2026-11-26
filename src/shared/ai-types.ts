import type { AiProvider } from "./types";

export type AdviceSource =
  | "geminiFlashLite"
  | "openAiCompatible"
  | "jev"
  | "localHeuristic"
  | "mock";

export type SittingComponentChoice = "none" | "antiHeal800g" | "hexdrinker" | "seekers" | "qss";

export type WinCondition =
  | "teamfight5v5"
  | "peelCarry"
  | "pickCatch"
  | "splitpush"
  | "playForObjectives"
  | "scaleSafe";

export type AugmentDecisionChoice = "augment1" | "augment2" | "augment3" | "reroll";

export interface MatchAdvice {
  readonly source: AdviceSource;
  readonly bestNextItemId: number;
  readonly bestNextItemName: string;
  readonly confidence: number;
  readonly microReason: string;
  readonly sittingComponent: SittingComponentChoice;
  readonly componentPriorityOverride: number | null;
  readonly componentPriorityName: string | null;
  readonly winCondition: WinCondition;
  readonly winConditionLabel: string;
  readonly focusPriority: string | null;
  readonly divergesFromLocal: boolean;
  readonly meetsConfidenceThreshold: boolean;
  readonly fromCache: boolean;
}

export interface AugmentScoreAdvice {
  readonly augmentId: string;
  readonly name: string;
  readonly score: number;
  readonly microReason: string;
}

export interface AugmentAdvice {
  readonly source: AdviceSource;
  readonly decision: AugmentDecisionChoice;
  readonly recommendedIndex: number | null;
  readonly confidence: number;
  readonly microReason: string;
  readonly scores: readonly AugmentScoreAdvice[];
  readonly fromCache: boolean;
}

export interface AiBudgetStatus {
  readonly provider: AiProvider;
  readonly configured: boolean;
  readonly callsUsed: number;
  readonly maxCalls: number;
  readonly augmentCallsUsed: number;
  readonly cooldownRemainingSec: number;
  readonly fallbackReason: string | null;
}

export interface MatchAdviceEnvelope {
  readonly advice: MatchAdvice;
  readonly budget: AiBudgetStatus;
}

export interface AugmentAdviceEnvelope {
  readonly advice: AugmentAdvice;
  readonly budget: AiBudgetStatus;
}
