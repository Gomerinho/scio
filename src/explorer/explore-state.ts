import { createMemo, createResource } from "solid-js";

import { exploreChampion, fetchChampionIndex, type ExploreResult, type ExploreRole } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { errorMessage } from "../shared/store-effects";
import type { IndexedChampion } from "../shared/types";
import type { ChampionsMode, ChampionsShell } from "./champions-model";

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

const ARAM_ROLES: Readonly<Record<Exclude<ChampionsMode, "rift">, ExploreRole>> = { aram: "aram", mayhem: "aramMayhem" };

export function useChampionIndex(props: ChampionsPageProps): () => readonly IndexedChampion[] | undefined {
  const [index] = createResource(
    () => `${props.store.config().eloBracket}:${props.store.patchStatus()?.patch ?? ""}:${String(props.store.championNames().length)}`,
    fetchChampionIndex,
  );
  return () => {
    if (index.error !== undefined) { return []; }
    return index.state === "ready" || index.state === "refreshing" ? index.latest : undefined;
  };
}

export interface Explore {
  readonly failure: () => string | null;
  readonly shown: () => ExploreResult | undefined;
  readonly retry: () => void;
}

export function useExplore(props: ChampionsPageProps): Explore {
  const request = createMemo<ExploreRequest | null>(() => {
    const { state } = props.shell;
    const champion = state.champion();
    if (champion === null) {
      return null;
    }
    const mode = state.mode();
    return mode === "rift" ? { champion, opponent: state.opponent(), role: state.role() } : { champion, opponent: null, role: ARAM_ROLES[mode] };
  });
  const [result, { refetch }] = createResource(request, async (req) => ({ request: req, data: await exploreChampion(req.champion, req.opponent, req.role) }));
  const shown = (): ExploreResult | undefined => {
    const latest = result.state === "ready" || result.state === "refreshing" ? result.latest : undefined;
    const req = request();
    return latest !== undefined && req !== null && latest.request.champion === req.champion && latest.request.role === req.role ? latest.data : undefined;
  };
  return { failure: () => (result.loading || result.error === undefined ? null : errorMessage(result.error)), shown, retry: () => { void refetch(); } };
}
