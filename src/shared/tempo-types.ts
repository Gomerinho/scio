export interface SkillRanks {
  readonly q: number;
  readonly w: number;
  readonly e: number;
  readonly r: number;
}

export type ActiveTimerKind = "inhibitor" | "baron" | "elder";

export interface ActiveTimerSnapshot {
  readonly kind: ActiveTimerKind;
  readonly label: string;
  readonly favorsAlly: boolean;
  readonly secondsRemaining: number;
}

export type EnemySpikeEffect = "legendary" | "stasis" | "cleanse" | "antiHeal";

export type EnemySpike =
  | { readonly kind: "level"; readonly level: number }
  | { readonly kind: "item"; readonly itemId: number; readonly name: string; readonly effect: EnemySpikeEffect };

export interface EnemySpikeAlert {
  readonly champion: string;
  readonly spike: EnemySpike;
  readonly expiresAtSec: number;
}

export interface InGameTempo {
  readonly skillRanks: SkillRanks | null;
  readonly activeTimers: readonly ActiveTimerSnapshot[];
  readonly spikeAlerts: readonly EnemySpikeAlert[];
}
