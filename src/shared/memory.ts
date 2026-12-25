import { createEffect, createSignal, on, onCleanup, onMount, type Accessor, type Setter } from "solid-js";

import {
  EMPTY_BUILD_REVIEW, EMPTY_STATS, fetchBuildReview, fetchDebrief, fetchLatestDebrief,
  fetchPersonalStats, fetchRecentMatches, importMatchHistory, subscribeDebrief, summarizeDebrief,
} from "./ipc";
import type { BuildReview, MatchDebrief, MatchRecord, PersonalStats, PoolSuggestion, WinRate } from "./memory-types";
import { errorMessage } from "./store-effects";
import type { AppPhase } from "./types";

export type LatestDebrief =
  | { readonly status: "loading" | "none" | "failed" }
  | { readonly status: "ready"; readonly debrief: MatchDebrief };

export interface Memory {
  readonly latest: Accessor<LatestDebrief>;
  readonly reload: () => void;
  readonly matches: Accessor<readonly MatchRecord[]>;
  readonly selected: Accessor<MatchDebrief | null>;
  readonly select: (matchId: number) => Promise<void>;
  readonly stats: Accessor<PersonalStats>;
  readonly builds: Accessor<BuildReview>;
  readonly summarizingId: Accessor<number | null>;
  readonly summarize: (matchId: number) => Promise<void>;
  readonly importHistory: () => Promise<readonly PoolSuggestion[]>;
}

const HISTORY_LIMIT = 30;

async function reportErrors(onError: (message: string | null) => void, task: () => Promise<void>): Promise<void> {
  try {
    await task();
  } catch (err: unknown) {
    onError(errorMessage(err));
  }
}

function fetchInsights(): Promise<readonly [PersonalStats, BuildReview]> {
  return Promise.all([fetchPersonalStats(), fetchBuildReview()]);
}

function createLatest(onError: (message: string | null) => void): {
  readonly latest: Accessor<LatestDebrief>;
  readonly setLatest: Setter<LatestDebrief>;
  readonly loadLatest: () => Promise<LatestDebrief>;
} {
  const [latest, setLatest] = createSignal<LatestDebrief>({ status: "loading" });
  const settle = (next: LatestDebrief): LatestDebrief => {
    setLatest((current) => (current.status === "ready" ? current : next));
    return next;
  };
  const loadLatest = async (): Promise<LatestDebrief> => {
    settle({ status: "loading" });
    try {
      const debrief = await fetchLatestDebrief();
      return settle(debrief === null ? { status: "none" } : { status: "ready", debrief });
    } catch (err: unknown) {
      onError(errorMessage(err));
      return settle({ status: "failed" });
    }
  };
  return { latest, setLatest, loadLatest };
}

function listenDebriefs(onNext: (debrief: MatchDebrief) => void, onError: (message: string) => void): void {
  let disposed = false;
  let unlisten: (() => void) | null = null;
  void subscribeDebrief(onNext).then((stop) => {
    if (disposed) {
      stop();
    } else {
      unlisten = stop;
    }
  }).catch((err: unknown) => { onError(errorMessage(err)); });
  onCleanup(() => {
    disposed = true;
    unlisten?.();
  });
}

export function createMemory(
  phase: Accessor<AppPhase>,
  onError: (message: string | null) => void,
  onDebrief?: (debrief: MatchDebrief) => void,
): Memory {
  const { latest, setLatest, loadLatest } = createLatest(onError);
  const [matches, setMatches] = createSignal<readonly MatchRecord[]>([]);
  const [selected, setSelected] = createSignal<MatchDebrief | null>(null);
  const [stats, setStats] = createSignal<PersonalStats>(EMPTY_STATS);
  const [builds, setBuilds] = createSignal<BuildReview>(EMPTY_BUILD_REVIEW);
  const [summarizingId, setSummarizingId] = createSignal<number | null>(null);
  let selectSeq = 0;

  const refreshStats = (): Promise<void> => reportErrors(onError, async () => { const [next, review] = await fetchInsights(); setStats(next); setBuilds(review); });
  const refreshMatches = (): Promise<void> => reportErrors(onError, async () => { setMatches(await fetchRecentMatches(HISTORY_LIMIT)); });
  const select = (matchId: number): Promise<void> =>
    reportErrors(onError, async () => {
      selectSeq += 1;
      const seq = selectSeq;
      const fetched = await fetchDebrief(matchId);
      if (seq === selectSeq) {
        setSelected(fetched);
      }
    });

  const loadAll = (): void => {
    const seq = selectSeq;
    void loadLatest().then((loaded) => {
      if (loaded.status !== "failed" && seq === selectSeq) {
        setSelected(loaded.status === "ready" ? loaded.debrief : null);
      }
    });
    void refreshStats();
    void refreshMatches();
  };
  const reload = (): void => {
    onError(null);
    loadAll();
  };

  onMount(() => {
    loadAll();
    listenDebriefs((next) => {
      selectSeq += 1;
      setLatest({ status: "ready", debrief: next });
      setSelected(next);
      onDebrief?.(next);
      void refreshStats();
      void refreshMatches();
    }, onError);
  });

  createEffect(on(phase, (current) => {
    if (current === "champSelect") {
      void refreshStats();
    }
  }, { defer: true }));

  const summarize = async (matchId: number): Promise<void> => {
    if (summarizingId() !== null) {
      return;
    }
    setSummarizingId(matchId);
    onError(null);
    try {
      const summarized = await summarizeDebrief(matchId);
      const same = (shown: MatchDebrief): boolean => shown.record.id === summarized.record.id;
      setLatest((shown) => (shown.status === "ready" && same(shown.debrief) ? { status: "ready", debrief: summarized } : shown));
      setSelected((shown) => (shown !== null && same(shown) ? summarized : shown));
    } catch (err: unknown) {
      onError(errorMessage(err));
    } finally {
      setSummarizingId(null);
    }
  };

  const importHistory = (): Promise<readonly PoolSuggestion[]> =>
    importMatchHistory().then(async (suggestions) => { await refreshStats(); return suggestions; });

  return { latest, reload, matches, selected, select, stats, builds, summarizingId, summarize, importHistory };
}

export function findWinRate(rows: readonly WinRate[], champion: string, subject = ""): WinRate | null {
  const wantedChampion = champion.toLowerCase();
  const wantedSubject = subject.toLowerCase();
  return rows.find((row) => row.champion.toLowerCase() === wantedChampion && row.subject.toLowerCase() === wantedSubject) ?? null;
}
