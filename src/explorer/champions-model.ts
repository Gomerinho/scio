import { batch, createSignal, type Accessor, type Setter } from "solid-js";

import { roleKey } from "../shared/icons";
import { normalizeKey } from "../shared/runes";
import type { ScioStore } from "../shared/store";
import type { ChampionPoolConfig, IndexedChampion, MatchOutcome, MatchRecord, PoolRoleKey, ResolvedCounter, RoleStanding } from "../shared/types";

export type ChampionsMode = "rift" | "aram" | "mayhem";
export type CounterList = "hard" | "easy";

export const POOL_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];

const RECENT_RESULTS = 5;

export interface ChampionsState {
  readonly champion: Accessor<string | null>;
  readonly mode: Accessor<ChampionsMode>;
  readonly role: Accessor<PoolRoleKey>;
  readonly opponent: Accessor<string | null>;
  readonly runeIdx: Accessor<number>;
  readonly query: Accessor<string>;
  readonly setQuery: Setter<string>;
  readonly roleFilter: Accessor<PoolRoleKey | null>;
  readonly setRoleFilter: Setter<PoolRoleKey | null>;
  readonly listScroll: Accessor<number>;
  readonly setListScroll: Setter<number>;
  readonly selectMode: (mode: ChampionsMode) => void;
  readonly selectRole: (role: PoolRoleKey) => void;
  readonly setRuneIdx: Setter<number>;
  readonly pickChampion: (name: string, role: PoolRoleKey) => void;
  readonly pickOpponent: (name: string | null) => void;
  readonly showList: () => void;
}

export function createChampionsState(): ChampionsState {
  const [champion, setChampion] = createSignal<string | null>(null);
  const [mode, setMode] = createSignal<ChampionsMode>("rift");
  const [role, setRole] = createSignal<PoolRoleKey>("mid");
  const [opponent, setOpponent] = createSignal<string | null>(null);
  const [runeIdx, setRuneIdx] = createSignal(0);
  const [query, setQuery] = createSignal("");
  const [roleFilter, setRoleFilter] = createSignal<PoolRoleKey | null>(null);
  const [listScroll, setListScroll] = createSignal(0);
  const pickChampion = (name: string, nextRole: PoolRoleKey): void => {
    batch(() => {
      setChampion(name);
      setRole(nextRole);
      setOpponent(null);
      setRuneIdx(0);
    });
  };
  const pickOpponent = (name: string | null): void => {
    batch(() => {
      setOpponent(name);
      setRuneIdx(0);
    });
  };
  const selectMode = (next: ChampionsMode): void => {
    batch(() => {
      setMode(next);
      setRuneIdx(0);
    });
  };
  const selectRole = (next: PoolRoleKey): void => {
    batch(() => {
      setRole(next);
      setOpponent(null);
      setRuneIdx(0);
    });
  };
  const showList = (): void => { setChampion(null); };
  return {
    champion, mode, role, opponent, runeIdx, query, setQuery, roleFilter, setRoleFilter, listScroll, setListScroll,
    selectMode, selectRole, setRuneIdx, pickChampion, pickOpponent, showList,
  };
}

export interface PoolDraft {
  readonly pool: Accessor<ChampionPoolConfig>;
  readonly change: (next: ChampionPoolConfig) => void;
}

function createPoolDraft(props: { readonly store: ScioStore }): PoolDraft {
  const [pending, setPending] = createSignal<ChampionPoolConfig | null>(null);
  let queue: Promise<void> = Promise.resolve();
  const change = (next: ChampionPoolConfig): void => {
    setPending(next);
    queue = queue.then(async () => {
      await props.store.updateConfig({ ...props.store.config(), championPool: next });
      if (pending() === next) {
        setPending(null);
      }
    });
  };
  return { pool: () => pending() ?? props.store.config().championPool, change };
}

export interface ChampionsShell {
  readonly state: ChampionsState;
  readonly pool: PoolDraft;
  readonly poolOpen: Accessor<boolean>;
  readonly openPool: (fromHub?: boolean) => void;
  readonly closePool: () => boolean;
}

export function createChampionsShell(props: { readonly store: ScioStore }): ChampionsShell {
  const [poolOpen, setPoolOpen] = createSignal(false);
  let backToHub = false;
  const openPool = (fromHub = false): void => {
    backToHub = fromHub;
    setPoolOpen(true);
  };
  const closePool = (): boolean => {
    const back = backToHub;
    backToHub = false;
    setPoolOpen(false);
    return back;
  };
  return { state: createChampionsState(), pool: createPoolDraft(props), poolOpen, openPool, closePool };
}

const sameName = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();

export function poolChampions(pool: ChampionPoolConfig): readonly string[] {
  return [...new Set(POOL_ROLES.flatMap((role) => pool[role]))];
}

export function poolRoleOf(pool: ChampionPoolConfig, champion: string): PoolRoleKey | null {
  return POOL_ROLES.find((role) => pool[role].some((name) => sameName(name, champion))) ?? null;
}

export function poolSize(pool: ChampionPoolConfig): number {
  return POOL_ROLES.reduce((sum, role) => sum + pool[role].length, 0);
}

function matchRank(name: string, needle: string): number {
  const key = normalizeKey(name);
  if (key === needle) {
    return 0;
  }
  return key.startsWith(needle) ? 1 : 2;
}

export function searchNames(names: readonly string[], query: string): readonly string[] {
  const needle = normalizeKey(query);
  const found = names.filter((name) => normalizeKey(name).includes(needle));
  return needle === "" ? found : found.toSorted((a, b) => matchRank(a, needle) - matchRank(b, needle));
}

export interface ListedChampion { readonly name: string; readonly standing: RoleStanding | null }

export function listChampions(names: readonly string[], index: readonly IndexedChampion[], role: PoolRoleKey | "aram" | null): readonly ListedChampion[] {
  if (role === null) {
    return names.map((name) => ({ name, standing: null }));
  }
  const byName = new Map(index.map((entry) => [entry.name, entry.standings]));
  const rankOf = (entry: ListedChampion): number => entry.standing?.rank ?? Number.MAX_SAFE_INTEGER;
  return names
    .map((name) => ({ name, standing: byName.get(name)?.find((entry) => entry.role === role) ?? null }))
    .filter((entry) => role === "aram" || entry.standing !== null)
    .toSorted((a, b) => rankOf(a) - rankOf(b));
}

export function mainRole(index: readonly IndexedChampion[], champion: string): PoolRoleKey | null {
  const standings = index.find((entry) => sameName(entry.name, champion))?.standings ?? [];
  return POOL_ROLES.find((role) => role === standings[0]?.role) ?? null;
}

export function defaultRole(champion: string, pool: ChampionPoolConfig, matches: readonly MatchRecord[], main: PoolRoleKey | null = null): PoolRoleKey {
  const played = matches.find((match) => match.mode !== "aram" && match.mode !== "aramMayhem" && sameName(match.champion, champion));
  return poolRoleOf(pool, champion) ?? (played === undefined ? null : roleKey(played.role)) ?? main ?? "mid";
}

export function recentChampions(matches: readonly MatchRecord[], limit: number): readonly string[] {
  return [...new Set(matches.map((match) => match.champion))].slice(0, limit);
}

function riftMatchesOf(matches: readonly MatchRecord[], champion: string): readonly MatchRecord[] {
  return matches.filter((match) => match.mode !== "aram" && match.mode !== "aramMayhem" && sameName(match.champion, champion));
}

export function recentOpponents(matches: readonly MatchRecord[], champion: string): readonly string[] {
  const names = riftMatchesOf(matches, champion).flatMap((match) => (match.opponent === null ? [] : [match.opponent]));
  return [...new Set(names)];
}

export function lastOutcomes(matches: readonly MatchRecord[], champion: string, opponent: string): readonly MatchOutcome[] {
  return riftMatchesOf(matches, champion)
    .filter((match) => match.outcome !== "unknown" && match.opponent !== null && sameName(match.opponent, opponent))
    .slice(0, RECENT_RESULTS)
    .map((match) => match.outcome);
}

export function counterList(matchups: readonly ResolvedCounter[], list: CounterList): readonly ResolvedCounter[] {
  const sorted = matchups.toSorted((a, b) => a.winRate - b.winRate);
  return list === "hard" ? sorted : sorted.toReversed();
}

export function findMatchup(matchups: readonly ResolvedCounter[], name: string): ResolvedCounter | null {
  return matchups.find((entry) => sameName(entry.championName, name)) ?? null;
}
