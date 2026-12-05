import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauriRuntime } from "./ipc";
import type { BuildReview, MatchDebrief, MatchRecord, PersonalStats, PoolSuggestion } from "./memory-types";

const DEBRIEF_EVENT = "scio://debrief";
const EMPTY_PLAN = { followedGames: 0, followedWins: 0, ignoredGames: 0, ignoredWins: 0 };
const EMPTY_GROUP = { champions: [], matchups: [], pages: [], augments: [], plan: EMPTY_PLAN };

export const EMPTY_STATS: PersonalStats = { rift: EMPTY_GROUP, aram: EMPTY_GROUP };

function unavailable<T>(): Promise<T> {
  return Promise.reject(new Error("Mémoire locale indisponible hors application Tauri."));
}

export function fetchLatestDebrief(): Promise<MatchDebrief | null> {
  return isTauriRuntime() ? invoke<MatchDebrief | null>("get_latest_debrief") : Promise.resolve(null);
}

export function fetchRecentMatches(limit: number): Promise<readonly MatchRecord[]> {
  return isTauriRuntime() ? invoke<readonly MatchRecord[]>("get_recent_matches", { limit }) : Promise.resolve([]);
}

export function fetchDebrief(matchId: number): Promise<MatchDebrief | null> {
  return isTauriRuntime() ? invoke<MatchDebrief | null>("get_debrief", { matchId }) : Promise.resolve(null);
}

export function summarizeDebrief(matchId: number): Promise<MatchDebrief> {
  return isTauriRuntime() ? invoke<MatchDebrief>("summarize_debrief", { matchId }) : unavailable();
}

export function listNotedOpponents(champion: string): Promise<readonly string[]> {
  return isTauriRuntime() ? invoke<string[]>("list_noted_opponents", { champion }) : Promise.resolve([]);
}

export function fetchMatchupNote(champion: string, opponent: string): Promise<string> {
  return isTauriRuntime() ? invoke<string>("get_matchup_note", { champion, opponent }) : Promise.resolve("");
}

export function saveMatchupNote(champion: string, opponent: string, note: string): Promise<string> {
  return isTauriRuntime() ? invoke<string>("save_matchup_note", { champion, opponent, note }) : unavailable();
}

export function fetchPersonalStats(): Promise<PersonalStats> {
  return isTauriRuntime() ? invoke<PersonalStats>("get_personal_stats") : Promise.resolve(EMPTY_STATS);
}

export const EMPTY_BUILD_REVIEW: BuildReview = { matchId: null, champions: [], detour: null, milestones: [], firstItem: null };

export function fetchBuildReview(): Promise<BuildReview> {
  return isTauriRuntime() ? invoke<BuildReview>("get_build_review") : Promise.resolve(EMPTY_BUILD_REVIEW);
}

export function importMatchHistory(): Promise<readonly PoolSuggestion[]> {
  return isTauriRuntime() ? invoke<readonly PoolSuggestion[]>("import_match_history") : unavailable();
}

export function subscribeDebrief(onDebrief: (debrief: MatchDebrief) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<MatchDebrief>(DEBRIEF_EVENT, (ev) => { onDebrief(ev.payload); }) : Promise.resolve(() => {});
}
