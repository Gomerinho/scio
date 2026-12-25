import { createEffect, createResource, createSignal, Match, on, Show, Switch, untrack, type JSX } from "solid-js";

import { fetchPlayerProfile } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import type { PlayerProfile } from "../shared/memory-types";
import { Skeleton } from "../shared/Skeleton";
import { KnownPlayers, PlayerSearch, type KnownPlayer } from "./PlayerPicker";
import { failureOf, ProfileError, type ProfileFailure } from "./ProfileError";
import { NamePortrait, ProfileSheet } from "./ProfileSheet";
import { RestingPortrait } from "./StateCard";

const RECENTS_KEY = "scio.profiles.recent";
const MAX_RECENTS = 6;

function isKnownPlayer(value: unknown): value is KnownPlayer {
  return typeof value === "object" && value !== null && "riotId" in value && typeof value.riotId === "string" && "solo" in value;
}

function loadRecents(): readonly KnownPlayer[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(RECENTS_KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((item) => isKnownPlayer(item)).slice(0, MAX_RECENTS) : [];
  } catch {
    return [];
  }
}

function saveRecents(recents: readonly KnownPlayer[]): boolean {
  try {
    localStorage.setItem(RECENTS_KEY, JSON.stringify(recents));
    return true;
  } catch {
    return false;
  }
}

export function ProfilesView(props: {
  readonly memory: Memory;
  readonly clientOpen: boolean;
  readonly champion: string | null;
  readonly onOpenDebrief: (matchId: number) => void;
}): JSX.Element {
  const [target, setTarget] = createSignal<string | null>(null);
  const [recents, setRecents] = createSignal<readonly KnownPlayer[]>(loadRecents());
  const [me, { refetch: refetchMe }] = createResource(() => fetchPlayerProfile(null));
  const [other, { refetch: refetchOther }] = createResource(target, (riotId) => fetchPlayerProfile(riotId));
  const shown = (): typeof me => (target() === null ? me : other);
  const failure = (): ProfileFailure | undefined => (shown().state === "errored" ? failureOf(shown().error) : undefined);
  const profile = (): PlayerProfile | undefined => (shown().state === "ready" ? shown()() : undefined);
  const debriefIds = (): ReadonlyMap<number, number> =>
    new Map(props.memory.matches().flatMap((match) => (match.gameId === null ? [] : [[match.gameId, match.id] as const])));
  const retry = (): void => { void (target() === null ? refetchMe() : refetchOther()); };
  const search = (riotId: string | null): void => {
    if (riotId === target()) { retry(); } else { setTarget(riotId); }
  };

  createEffect(on(() => props.clientOpen, (open) => {
    if (!open) { return; }
    if (me.state === "errored") { void refetchMe(); }
    if (target() !== null && other.state === "errored") { void refetchOther(); }
  }, { defer: true }));

  createEffect(() => {
    if (target() === null || other.state !== "ready") { return; }
    const found = other();
    const rest = untrack(recents).filter((player) => player.riotId.toLowerCase() !== found.riotId.toLowerCase());
    const next = [{ riotId: found.riotId, solo: found.solo }, ...rest].slice(0, MAX_RECENTS);
    setRecents(next);
    saveRecents(next);
  });

  return (
    <div class="space-y-8">
      <div class="space-y-4">
        <PlayerSearch onSearch={search} />
        <KnownPlayers me={me.state === "ready" ? me() : null} recents={recents()} lastGame={props.memory.matches()[0]} target={target()} onSelect={search} />
      </div>
      <Switch
        fallback={
          <>
            <Show when={target()} fallback={<RestingPortrait champion={props.champion} />}>{(riotId) => <NamePortrait riotId={riotId()} />}</Show>
            <Skeleton />
          </>
        }
      >
        <Match when={failure()}>
          {(error) => <><RestingPortrait champion={props.champion} /><ProfileError failure={error()} target={target()} clientOpen={props.clientOpen} onRetry={retry} /></>}
        </Match>
        <Match when={profile()}>
          {(ready) => <ProfileSheet profile={ready()} debriefIds={debriefIds()} onOpenDebrief={props.onOpenDebrief} />}
        </Match>
      </Switch>
    </div>
  );
}
