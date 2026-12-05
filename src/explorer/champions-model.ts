import { batch, createSignal, type Accessor, type Setter } from "solid-js";

import { roleKey } from "../shared/icons";
import { t } from "../shared/i18n";
import type { MatchOutcome, MatchRecord } from "../shared/memory-types";
import type { BuildPage, ResolvedCounter } from "../shared/meta-types";
import type { ScioStore } from "../shared/store";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { saveSettings } from "../shell/saveSettings";
import type { TierLetter } from "./ipc-explorer";

export type ChampionsMode = "rift" | "aram";
export type CounterList = "hard" | "easy";

export const POOL_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];

const QUICK_COUNT = 5;
const RECENT_RESULTS = 5;

export interface ChampionsState {
  readonly champion: Accessor<string | null>;
  readonly mode: Accessor<ChampionsMode>;
  readonly role: Accessor<PoolRoleKey>;
  readonly opponent: Accessor<string | null>;
  readonly pageId: Accessor<string | null>;
  readonly runeIdx: Accessor<number>;
  readonly selectMode: (mode: ChampionsMode) => void;
  readonly selectRole: (role: PoolRoleKey) => void;
  readonly setPageId: Setter<string | null>;
  readonly setRuneIdx: Setter<number>;
  readonly pickChampion: (name: string, role: PoolRoleKey) => void;
  readonly pickOpponent: (name: string | null) => void;
}

export function createChampionsState(): ChampionsState {
  const [champion, setChampion] = createSignal<string | null>(null);
  const [mode, setMode] = createSignal<ChampionsMode>("rift");
  const [role, setRole] = createSignal<PoolRoleKey>("mid");
  const [opponent, setOpponent] = createSignal<string | null>(null);
  const [pageId, setPageId] = createSignal<string | null>(null);
  const [runeIdx, setRuneIdx] = createSignal(0);
  const resetPage = (): void => {
    setPageId(null);
    setRuneIdx(0);
  };
  const pickChampion = (name: string, nextRole: PoolRoleKey): void => {
    batch(() => {
      setChampion(name);
      setRole(nextRole);
      setOpponent(null);
      resetPage();
    });
  };
  const pickOpponent = (name: string | null): void => {
    batch(() => {
      setOpponent(name);
      resetPage();
    });
  };
  const selectMode = (next: ChampionsMode): void => {
    batch(() => {
      setMode(next);
      resetPage();
    });
  };
  const selectRole = (next: PoolRoleKey): void => {
    batch(() => {
      setRole(next);
      setOpponent(null);
      resetPage();
    });
  };
  return { champion, mode, role, opponent, pageId, runeIdx, selectMode, selectRole, setPageId, setRuneIdx, pickChampion, pickOpponent };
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
      await saveSettings(props.store, { ...props.store.config(), championPool: next });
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

export function poolRoleOf(pool: ChampionPoolConfig, champion: string): PoolRoleKey | null {
  return POOL_ROLES.find((role) => pool[role].some((name) => sameName(name, champion))) ?? null;
}

export function defaultRole(champion: string, pool: ChampionPoolConfig, matches: readonly MatchRecord[]): PoolRoleKey {
  const played = matches.find((match) => match.mode !== "aram" && match.mode !== "aramMayhem" && sameName(match.champion, champion));
  return poolRoleOf(pool, champion) ?? (played === undefined ? null : roleKey(played.role)) ?? "mid";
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

export function quickOpponents(recent: readonly string[], matchups: readonly ResolvedCounter[], selected: string | null): readonly string[] {
  const hardest = counterList(matchups, "hard").slice(0, QUICK_COUNT).map((entry) => entry.championName);
  const quick = [...new Set([...recent, ...hardest])].slice(0, QUICK_COUNT);
  if (selected === null || quick.some((name) => sameName(name, selected))) {
    return quick;
  }
  return [selected, ...quick.slice(0, QUICK_COUNT - 1)];
}

export function findMatchup(matchups: readonly ResolvedCounter[], name: string): ResolvedCounter | null {
  return matchups.find((entry) => sameName(entry.championName, name)) ?? null;
}

export function toTierLetter(raw: string | null): TierLetter | null {
  const letter = raw?.charAt(0) ?? "";
  return letter === "S" || letter === "A" || letter === "B" || letter === "C" || letter === "D" ? letter : null;
}

function insightText(page: BuildPage): string {
  const { style, pros, cons } = page.insight;
  const reasons = [...pros.slice(0, 2), ...cons.slice(0, 1).map((con) => `${t("mais")} ${con.charAt(0).toLowerCase()}${con.slice(1)}`)];
  return reasons.join(" · ") || style;
}

export function pageLabel(name: string): string {
  const [archetype = name, item] = name.split(" · ");
  if (item !== undefined) {
    return item;
  }
  const words = archetype.split(" ").map((word) => (word === "AP" || word === "AD" ? word : word.toLowerCase())).join(" ");
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`;
}

export function whyText(page: BuildPage, opponent: string | null, adaptations: readonly string[]): string | null {
  const tail = [insightText(page), ...(opponent === null ? [] : adaptations)].filter((part) => part.length > 0).join(" · ");
  if (tail.length === 0) {
    return null;
  }
  const label = pageLabel(page.name);
  return opponent === null ? `${label} : ${tail}` : `${t("Contre")} ${opponent} : ${label}, ${tail.charAt(0).toLowerCase()}${tail.slice(1)}`;
}
