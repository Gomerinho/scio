import { createEffect, createSignal, on, onCleanup, onMount, type Accessor } from "solid-js";

import {
  EMPTY_BUILD_REVIEW,
  EMPTY_STATS,
  fetchBuildReview,
  fetchDebrief,
  fetchLatestDebrief,
  fetchRecentMatches,
  fetchPersonalStats,
  importMatchHistory,
  subscribeDebrief,
  summarizeDebrief,
} from "./ipc-memory";
import type { BuildReview, MatchDebrief, MatchRecord, PersonalStats, PoolSuggestion, WinRate } from "./memory-types";
import { errorMessage } from "./store-effects";
import type { AppPhase } from "./types";

export interface Memory {
  readonly debrief: Accessor<MatchDebrief | null>;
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

function sameRecordOr(summarized: MatchDebrief): (shown: MatchDebrief | null) => MatchDebrief | null {
  return (shown) => (shown?.record.id === summarized.record.id ? summarized : shown);
}

function fetchInsights(): Promise<readonly [PersonalStats, BuildReview]> {
  return Promise.all([fetchPersonalStats(), fetchBuildReview()]);
}

export function createMemory(
  phase: Accessor<AppPhase>,
  onError: (message: string | null) => void,
  onDebrief?: (debrief: MatchDebrief) => void,
): Memory {
  const [debrief, setDebrief] = createSignal<MatchDebrief | null>(null);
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

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    const mountSeq = selectSeq;
    void fetchLatestDebrief().then((latest) => {
      setDebrief((current) => current ?? latest);
      if (mountSeq === selectSeq) {
        setSelected(latest);
      }
    }, (err: unknown) => { onError(errorMessage(err)); });
    void refreshStats();
    void refreshMatches();
    void subscribeDebrief((next) => {
      selectSeq += 1;
      setDebrief(next);
      setSelected(next);
      onDebrief?.(next);
      void refreshStats();
      void refreshMatches();
    }).then((stop) => {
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
      const replaceIfSame = sameRecordOr(await summarizeDebrief(matchId));
      setDebrief(replaceIfSame);
      setSelected(replaceIfSame);
    } catch (err: unknown) {
      onError(errorMessage(err));
    } finally {
      setSummarizingId(null);
    }
  };

  const importHistory = (): Promise<readonly PoolSuggestion[]> =>
    importMatchHistory().then(async (suggestions) => { await refreshStats(); return suggestions; });

  return { debrief, matches, selected, select, stats, builds, summarizingId, summarize, importHistory };
}

export function findWinRate(rows: readonly WinRate[], champion: string, subject = ""): WinRate | null {
  const wantedChampion = champion.toLowerCase();
  const wantedSubject = subject.toLowerCase();
  return rows.find((row) => row.champion.toLowerCase() === wantedChampion && row.subject.toLowerCase() === wantedSubject) ?? null;
}
