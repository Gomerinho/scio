import { createEffect, createResource, createSignal, For, Match, Show, Switch, untrack, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { fetchPlayerProfile } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import type { PlayerProfile, ProfileGame, Rank } from "../shared/memory-types";
import { rankLabel, RankSeal, rankWinRate, RiotIdText } from "../shared/RankSeal";
import { Skeleton } from "../shared/Skeleton";
import { Portrait, PortraitName } from "../shell/Portrait";
import { GameRow, GamesSummary } from "./ProfileGames";

interface RecentPlayer { readonly riotId: string; readonly solo: Rank | null }
type ProfileState =
  | { readonly kind: "loading" }
  | { readonly kind: "error"; readonly message: string }
  | { readonly kind: "ready"; readonly profile: PlayerProfile };

const RECENTS_KEY = "scio.profiles.recent";
const MAX_RECENTS = 6;

function isRecentPlayer(value: unknown): value is RecentPlayer {
  return typeof value === "object" && value !== null && "riotId" in value && typeof value.riotId === "string" && "solo" in value;
}

function loadRecents(): readonly RecentPlayer[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(RECENTS_KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((item) => isRecentPlayer(item)).slice(0, MAX_RECENTS) : [];
  } catch {
    return [];
  }
}

function saveRecents(recents: readonly RecentPlayer[]): boolean {
  try {
    localStorage.setItem(RECENTS_KEY, JSON.stringify(recents));
    return true;
  } catch {
    return false;
  }
}

function errorText(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error);
  if (message.includes("client LoL")) { return t("Ouvre le client LoL pour lire les profils."); }
  return message.charAt(0).toUpperCase() + message.slice(1);
}

function PlayerTab(props: { readonly riotId: string; readonly rank: Rank | null; readonly active: boolean; readonly onSelect: () => void }): JSX.Element {
  return (
    <button
      type="button" aria-pressed={props.active} title={rankLabel(props.rank)}
      class="-mx-2 inline-flex h-9 items-center gap-2 rounded-sm px-2" classList={{ "bg-panel font-semibold": props.active, "text-muted hover:text-base-content": !props.active }}
      onClick={() => { props.onSelect(); }}
    >
      <RankSeal rank={props.rank} size={24} />
      <RiotIdText riotId={props.riotId} />
    </button>
  );
}

function RankLine(props: { readonly queue: string; readonly rank: Rank | null }): JSX.Element {
  return (
    <div class="mt-4 flex items-center gap-3">
      <RankSeal rank={props.rank} size={44} />
      <p class="min-w-0">
        <b class="block text-lg leading-tight font-semibold">{rankLabel(props.rank)}</b>
        <span class="text-muted">
          {props.queue}
          <Show when={props.rank}>{(rank) => <>, {rank().lp} LP{rankWinRate(rank())}</>}</Show>
        </span>
      </p>
    </div>
  );
}

function favorite(games: readonly ProfileGame[]): string | null {
  const counts = new Map<string, number>();
  for (const game of games) { if (game.champion !== "") { counts.set(game.champion, (counts.get(game.champion) ?? 0) + 1); } }
  return [...counts].toSorted((a, b) => b[1] - a[1])[0]?.[0] ?? null;
}

function ProfileSheet(props: { readonly profile: PlayerProfile; readonly debriefIds: ReadonlyMap<number, number>; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  return (
    <>
      <Portrait champion={favorite(props.profile.games)}>
        {() => (
          <>
            <PortraitName name={gameName(props.profile.riotId)} />
            <RankLine queue={t("Solo/Duo")} rank={props.profile.solo} />
            <RankLine queue={t("Flex")} rank={props.profile.flex} />
          </>
        )}
      </Portrait>
      <Show when={props.profile.games.length > 0} fallback={<h2 class="text-title">{t("Aucune partie récente dans le client")}</h2>}>
        <section>
          <GamesSummary games={props.profile.games} />
          <ul class="mt-6">
            <For each={props.profile.games}>{(game) => <GameRow game={game} debriefId={props.debriefIds.get(game.gameId) ?? null} onOpen={props.onOpenDebrief} />}</For>
          </ul>
        </section>
      </Show>
    </>
  );
}

const gameName = (riotId: string): string => riotId.split("#")[0] ?? riotId;

function ProfilePane(props: { readonly target: string | null; readonly state: ProfileState; readonly debriefIds: ReadonlyMap<number, number>; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  return (
    <Switch
      fallback={
        <>
          <Portrait champion={null}>{() => <PortraitName name={gameName(props.target ?? "")} />}</Portrait>
          <Skeleton />
        </>
      }
    >
      <Match when={props.state.kind === "error" ? props.state : undefined}>
        {(error) => <p class="text-lg text-muted">{error().message}</p>}
      </Match>
      <Match when={props.state.kind === "ready" ? props.state : undefined}>
        {(ready) => <ProfileSheet profile={ready().profile} debriefIds={props.debriefIds} onOpenDebrief={props.onOpenDebrief} />}
      </Match>
    </Switch>
  );
}

export function ProfilesView(props: { readonly memory: Memory; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  const [target, setTarget] = createSignal<string | null>(null);
  const [draft, setDraft] = createSignal("");
  const [recents, setRecents] = createSignal<readonly RecentPlayer[]>(loadRecents());
  const [me] = createResource(() => fetchPlayerProfile(null));
  const [other] = createResource(target, (riotId) => fetchPlayerProfile(riotId));
  const myRank = (): Rank | null => (me.state === "ready" ? me().solo : null);
  const shown = (): ProfileState => {
    const res = target() === null ? me : other;
    if (res.state === "errored") { return { kind: "error", message: errorText(res.error) }; }
    return res.state === "ready" ? { kind: "ready", profile: res() } : { kind: "loading" };
  };
  const debriefIds = (): ReadonlyMap<number, number> =>
    new Map(props.memory.matches().flatMap((match) => (match.gameId === null ? [] : [[match.gameId, match.id] as const])));

  createEffect(() => {
    if (target() === null || other.state !== "ready") { return; }
    const found = other();
    const rest = untrack(recents).filter((player) => player.riotId.toLowerCase() !== found.riotId.toLowerCase());
    const next = [{ riotId: found.riotId, solo: found.solo }, ...rest].slice(0, MAX_RECENTS);
    setRecents(next);
    saveRecents(next);
  });

  const search = (): void => {
    const riotId = draft().trim();
    if (riotId !== "") { setTarget(riotId); }
  };

  return (
    <div class="space-y-12">
      <div class="space-y-4 pt-2">
        <div class="flex gap-2">
          <input
            class="h-9 min-w-0 flex-1 rounded-sm bg-panel px-3 placeholder:text-muted"
            placeholder={t("Chercher un joueur, Nom#TAG")} aria-label={t("Riot ID du joueur")} value={draft()}
            onInput={(event) => { setDraft(event.currentTarget.value); }}
            onKeyDown={(event) => { if (event.key === "Enter") { search(); } }}
          />
          <button type="button" class="h-9 rounded-sm bg-base-300 px-4 font-semibold hover:brightness-125" onClick={search}>{t("Chercher")}</button>
        </div>
        <div class="flex flex-wrap items-center gap-x-6 gap-y-1">
          <Show when={me.state === "ready" ? me() : undefined}>
            {(mine) => <PlayerTab riotId={mine().riotId} rank={myRank()} active={target() === null} onSelect={() => { setTarget(null); }} />}
          </Show>
          <For each={recents()}>
            {(player) => (
              <PlayerTab
                riotId={player.riotId} rank={player.solo}
                active={target()?.toLowerCase() === player.riotId.toLowerCase()}
                onSelect={() => { setTarget(player.riotId); }}
              />
            )}
          </For>
        </div>
      </div>
      <ProfilePane target={target()} state={shown()} debriefIds={debriefIds()} onOpenDebrief={props.onOpenDebrief} />
    </div>
  );
}
