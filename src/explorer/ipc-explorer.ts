import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime } from "../shared/ipc";
import type { AdaptedRunePage, AramBalanceModifiers, AugmentSynergy, BuildPage, PoolRoleKey, ResolvedCounter, SkillKey } from "../shared/types";

export type ExploreRole = PoolRoleKey | "aramMayhem";

export type TierLetter = "S" | "A" | "B" | "C" | "D";

export interface ExploreResult {
  readonly champion: string;
  readonly opponent: string | null;
  readonly role: ExploreRole;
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

export function exploreChampion(champion: string, opponent: string | null, role: ExploreRole): Promise<ExploreResult> {
  return isTauriRuntime()
    ? invoke<ExploreResult>("explore_champion", { champion, opponent, role })
    : Promise.reject(new Error("Fiche champion disponible dans l'application Scio"));
}
