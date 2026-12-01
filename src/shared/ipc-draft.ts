import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime, mockSnapPost } from "./ipc";
import { devMockRequest } from "./ipc-defaults";
import type { AppSnapshot, DraftCoach, PoolRoleKey } from "./types";

function isDraftCoach(value: unknown): value is DraftCoach {
  return typeof value === "object" && value !== null && "pool" in value && "bench" in value;
}

export function fetchDraftCoach(
  opponentOverride: string | null,
  roleOverride: PoolRoleKey | null,
): Promise<DraftCoach | null> {
  return isTauriRuntime()
    ? invoke<DraftCoach>("get_draft_coach", { opponentOverride, roleOverride })
    : devMockRequest<DraftCoach | null>({
        path: "/draft-coach",
        method: "POST",
        fallback: null,
        guard: (v): v is DraftCoach | null => v === null || isDraftCoach(v),
        body: { opponentOverride, roleOverride },
      });
}

export function importSummonerSpells(
  spells: readonly [number, number],
  expectedChampionId: number,
): Promise<AppSnapshot> {
  return isTauriRuntime()
    ? invoke<AppSnapshot>("import_summoner_spells", { spells, expectedChampionId })
    : mockSnapPost("/mock/import-spells", { spells, expectedChampionId });
}
