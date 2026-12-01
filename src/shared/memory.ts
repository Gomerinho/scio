import { createEffect, createSignal, on, onCleanup, onMount, type Accessor } from "solid-js";

import {
  EMPTY_STATS,
  fetchLatestDebrief,
  fetchPersonalStats,
  importMatchHistory,
  subscribeDebrief,
  summarizeDebrief,
} from "./ipc-memory";
import type { MatchDebrief, PersonalStats, PoolSuggestion, WinRate } from "./memory-types";
import { errorMessage } from "./store-effects";
import type { AppPhase } from "./types";

export interface Memory {
  readonly debrief: Accessor<MatchDebrief | null>;
  readonly stats: Accessor<PersonalStats>;
  readonly summarizing: Accessor<boolean>;
  readonly summarize: () => Promise<void>;
  readonly importHistory: () => Promise<readonly PoolSuggestion[]>;
}

export function createMemory(
  phase: Accessor<AppPhase>,
  onError: (message: string | null) => void,
  onDebrief?: (debrief: MatchDebrief) => void,
): Memory {
  const [debrief, setDebrief] = createSignal<MatchDebrief | null>(null);
  const [stats, setStats] = createSignal<PersonalStats>(EMPTY_STATS);
  const [summarizing, setSummarizing] = createSignal(false);

  const refreshStats = async (): Promise<void> => {
    try {
      setStats(await fetchPersonalStats());
    } catch (err: unknown) {
      onError(errorMessage(err));
    }
  };

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void fetchLatestDebrief().then(setDebrief, (err: unknown) => { onError(errorMessage(err)); });
    void refreshStats();
    void subscribeDebrief((next) => {
      setDebrief(next);
      onDebrief?.(next);
      void refreshStats();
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

  const summarize = async (): Promise<void> => {
    const current = debrief();
    if (current === null || summarizing()) {
      return;
    }
    setSummarizing(true);
    onError(null);
    try {
      const summarized = await summarizeDebrief(current.record.id);
      setDebrief((shown) => (shown?.record.id === summarized.record.id ? summarized : shown));
    } catch (err: unknown) {
      onError(errorMessage(err));
    } finally {
      setSummarizing(false);
    }
  };

  const importHistory = async (): Promise<readonly PoolSuggestion[]> => {
    const suggestions = await importMatchHistory();
    await refreshStats();
    return suggestions;
  };

  return { debrief, stats, summarizing, summarize, importHistory };
}

export function findWinRate(rows: readonly WinRate[], champion: string, subject = ""): WinRate | null {
  const wantedChampion = champion.toLowerCase();
  const wantedSubject = subject.toLowerCase();
  return rows.find((row) => row.champion.toLowerCase() === wantedChampion && row.subject.toLowerCase() === wantedSubject) ?? null;
}
