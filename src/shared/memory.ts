import { createEffect, createSignal, on, onCleanup, onMount, type Accessor, type Setter } from "solid-js";

import {
  EMPTY_BUILD_REVIEW, EMPTY_STATS, fetchBuildReview, fetchDebrief, fetchLatestDebrief,
  fetchPersonalStats, fetchRecentMatches, importMatchHistory, subscribeDebrief, summarizeDebrief,
} from "./ipc";
import type { BuildReview, MatchDebrief, MatchRecord, PersonalStats, PoolSuggestion, WinRate } from "./memory-types";
import { errorMessage } from "./store-effects";
import type { AppPhase } from "./types";

export type LoadState = "loading" | "ready" | "failed";

export interface Memory {
  readonly gamesState: Accessor<LoadState>;
  readonly debriefState: Accessor<LoadState>;
  readonly statsState: Accessor<LoadState>;
  readonly reload: () => void;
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

async function reportErrors(
  onError: (message: string | null) => void,
  task: () => Promise<void>,
  setState?: Setter<LoadState>,
): Promise<void> {
  setState?.((state) => (state === "failed" ? "loading" : state));
  try {
    await task();
    setState?.("ready");
  } catch (err: unknown) {
    setState?.((state) => (state === "ready" ? state : "failed"));
    onError(errorMessage(err));
  }
}

function sameRecordOr(summarized: MatchDebrief): (shown: MatchDebrief | null) => MatchDebrief | null {
  return (shown) => (shown?.record.id === summarized.record.id ? summarized : shown);
}

interface Selection {
  readonly debrief: Accessor<MatchDebrief | null>;
  readonly setDebrief: Setter<MatchDebrief | null>;
  readonly selected: Accessor<MatchDebrief | null>;
  readonly setSelected: Setter<MatchDebrief | null>;
  readonly debriefState: Accessor<LoadState>;
  readonly select: (matchId: number) => Promise<void>;
  readonly loadLatest: () => Promise<void>;
  readonly showLatest: (next: MatchDebrief) => void;
}

function createSelection(onError: (message: string | null) => void): Selection {
  const [debrief, setDebrief] = createSignal<MatchDebrief | null>(null);
  const [selected, setSelected] = createSignal<MatchDebrief | null>(null);
  const [debriefState, setDebriefState] = createSignal<LoadState>("loading");
  let selectSeq = 0;

  const select = (matchId: number): Promise<void> =>
    reportErrors(onError, async () => {
      selectSeq += 1;
      const seq = selectSeq;
      const fetched = await fetchDebrief(matchId);
      if (seq === selectSeq) {
        setSelected(fetched);
      }
    }, setDebriefState);
  const loadLatest = (): Promise<void> => {
    const seq = selectSeq;
    return reportErrors(onError, async () => {
      const latest = await fetchLatestDebrief();
      setDebrief((current) => current ?? latest);
      if (seq === selectSeq) {
        setSelected(latest);
      }
    }, setDebriefState);
  };
  const showLatest = (next: MatchDebrief): void => {
    selectSeq += 1;
    setDebrief(next);
    setSelected(next);
    setDebriefState("ready");
  };
  return { debrief, setDebrief, selected, setSelected, debriefState, select, loadLatest, showLatest };
}

function fetchInsights(): Promise<readonly [PersonalStats, BuildReview]> {
  return Promise.all([fetchPersonalStats(), fetchBuildReview()]);
}

export function createMemory(
  phase: Accessor<AppPhase>,
  onError: (message: string | null) => void,
  onDebrief?: (debrief: MatchDebrief) => void,
): Memory {
  const { debrief, setDebrief, selected, setSelected, debriefState, select, loadLatest, showLatest } = createSelection(onError);
  const [matches, setMatches] = createSignal<readonly MatchRecord[]>([]);
  const [stats, setStats] = createSignal<PersonalStats>(EMPTY_STATS);
  const [builds, setBuilds] = createSignal<BuildReview>(EMPTY_BUILD_REVIEW);
  const [summarizingId, setSummarizingId] = createSignal<number | null>(null);
  const [gamesState, setGamesState] = createSignal<LoadState>("loading");
  const [statsState, setStatsState] = createSignal<LoadState>("loading");

  const refreshStats = (): Promise<void> => reportErrors(onError, async () => { const [next, review] = await fetchInsights(); setStats(next); setBuilds(review); }, setStatsState);
  const refreshMatches = (): Promise<void> => reportErrors(onError, async () => { setMatches(await fetchRecentMatches(HISTORY_LIMIT)); }, setGamesState);
  const reload = (): void => {
    onError(null);
    void loadLatest();
    void refreshStats();
    void refreshMatches();
  };

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void loadLatest();
    void refreshStats();
    void refreshMatches();
    void subscribeDebrief((next) => {
      showLatest(next);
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

  return {
    gamesState, debriefState, statsState, reload, debrief, matches, selected, select, stats, builds, summarizingId, summarize, importHistory,
  };
}

export function findWinRate(rows: readonly WinRate[], champion: string, subject = ""): WinRate | null {
  const wantedChampion = champion.toLowerCase();
  const wantedSubject = subject.toLowerCase();
  return rows.find((row) => row.champion.toLowerCase() === wantedChampion && row.subject.toLowerCase() === wantedSubject) ?? null;
}
