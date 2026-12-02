import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime } from "../shared/ipc";
import type { BuildPage, PoolRoleKey } from "../shared/types";

export type ExploreRole = PoolRoleKey | "aram";

export interface ExploreResult {
  readonly champion: string;
  readonly opponent: string | null;
  readonly buildPages: readonly BuildPage[];
}

export function exploreChampion(champion: string, opponent: string | null, role: ExploreRole): Promise<ExploreResult> {
  return isTauriRuntime()
    ? invoke<ExploreResult>("explore_champion", { champion, opponent, role })
    : Promise.reject(new Error("Explorateur disponible dans l'application Scio"));
}
