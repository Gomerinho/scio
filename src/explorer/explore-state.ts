import { createEffect, createMemo, createResource } from "solid-js";

import { exploreChampion, type ExploreResult, type ExploreRole } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { errorMessage } from "../shared/store-effects";
import { defaultRole, POOL_ROLES, recentChampions, type ChampionsShell } from "./champions-model";

interface ExploreRequest {
  readonly champion: string;
  readonly opponent: string | null;
  readonly role: ExploreRole;
}

export interface ChampionsPageProps {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly shell: ChampionsShell;
  readonly onBackToHub: () => void;
}

export function useDefaultChampion(props: ChampionsPageProps): void {
  createEffect(() => {
    const { state, pool } = props.shell;
    if (state.champion() !== null || props.store.championNames().length === 0) {
      return;
    }
    const current = pool.pool();
    const candidate = recentChampions(props.memory.matches(), 1)[0] ?? POOL_ROLES.flatMap((role) => current[role])[0];
    if (candidate !== undefined) {
      state.pickChampion(candidate, defaultRole(candidate, current, props.memory.matches()));
    }
  });
}

export function useExplore(props: ChampionsPageProps): { readonly failure: () => string | null; readonly shown: () => ExploreResult | undefined } {
  const request = createMemo<ExploreRequest | null>(() => {
    const { state } = props.shell;
    const champion = state.champion();
    if (champion === null) {
      return null;
    }
    const aram = state.mode() === "aram";
    return { champion, opponent: aram ? null : state.opponent(), role: aram ? "aramMayhem" : state.role() };
  });
  const [result] = createResource(request, async (req) => ({ request: req, data: await exploreChampion(req.champion, req.opponent, req.role) }));
  const shown = (): ExploreResult | undefined => {
    const latest = result.state === "ready" || result.state === "refreshing" ? result.latest : undefined;
    const req = request();
    return latest !== undefined && req !== null && latest.request.champion === req.champion && latest.request.role === req.role ? latest.data : undefined;
  };
  return { failure: () => (result.error === undefined ? null : errorMessage(result.error)), shown };
}
