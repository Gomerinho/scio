import { createEffect, createResource, createSignal, For, Match, Show, Switch, untrack, type JSX } from "solid-js";

import { formatGameTime, formatModeLabel, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, rankEmblemUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import { fetchPlayerProfile } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import type { LadderTier, PlayerProfile, ProfileGame, Rank } from "../shared/memory-types";
import { formatKda, OUTCOME_LABELS, OUTCOME_TONES } from "./DebriefParts";
import { dayLabel, hourOf } from "./MatchList";

interface RecentPlayer { readonly riotId: string; readonly solo: Rank | null }
type ProfileState =
  | { readonly kind: "loading" }
  | { readonly kind: "error"; readonly message: string }
  | { readonly kind: "ready"; readonly profile: PlayerProfile };

const RECENTS_KEY = "scio.profiles.recent";
const MAX_RECENTS = 6;
const ROMAN = ["", "I", "II", "III", "IV"] as const;
const TIER_LABELS: Readonly<Record<LadderTier, string>> = {
  iron: "Fer", bronze: "Bronze", silver: "Argent", gold: "Or", platinum: "Platine", emerald: "Émeraude",
  diamond: "Diamant", master: "Maître", grandmaster: "Grand Maître", challenger: "Challenger",
};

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

function rankLabel(rank: Rank | null): string {
  if (rank === null) { return t("Non classé"); }
  const tier = t(TIER_LABELS[rank.tier]);
  return rank.division === null ? tier : `${tier} ${ROMAN[rank.division] ?? ""}`;
}

function rankWinRate(rank: Rank): string {
  const games = rank.wins + rank.losses;
  return games === 0 ? "" : ` · ${formatWinRate(rank.wins / games)} WR`;
}

function errorText(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error);
  if (message.includes("client LoL")) { return t("Ouvre le client LoL pour lire les profils."); }
  return message.charAt(0).toUpperCase() + message.slice(1);
}

const EMBLEM_ZOOM = 4.6;

function RankSeal(props: { readonly rank: Rank | null; readonly size: number }): JSX.Element {
  const box = (): JSX.CSSProperties => ({ width: `${String(props.size)}px`, height: `${String(props.size)}px` });
  return (
    <Show
      when={props.rank}
      fallback={
        <svg viewBox="-10 -10 64 64" width={props.size} height={props.size} aria-hidden="true" class="shrink-0 text-muted">
          <path d="M22 2 39 12v20L22 42 5 32V12Z" fill="currentColor" fill-opacity="0.13" stroke="currentColor" stroke-width="2" />
        </svg>
      }
    >
      {(rank) => (
        <span class="relative shrink-0 overflow-hidden" style={box()} aria-hidden="true">
          <img
            src={rankEmblemUrl(rank().tier)} alt="" draggable={false}
            class="absolute top-1/2 left-1/2 max-w-none -translate-x-1/2 -translate-y-1/2"
            style={{ width: `${String(props.size * EMBLEM_ZOOM)}px` }}
          />
        </span>
      )}
    </Show>
  );
}

function RiotIdText(props: { readonly riotId: string }): JSX.Element {
  const parts = (): readonly [string, string] => {
    const at = props.riotId.lastIndexOf("#");
    return at < 0 ? [props.riotId, ""] : [props.riotId.slice(0, at), props.riotId.slice(at)];
  };
  return <>{parts()[0]}<span class="text-muted">{parts()[1]}</span></>;
}

function PlayerRow(props: { readonly riotId: string; readonly rank: Rank | null; readonly active: boolean; readonly onSelect: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-pressed={props.active}
      class="flex w-full items-center gap-2.5 rounded-[10px] border px-2.5 py-2 text-left transition-colors"
      classList={{ "border-frame bg-base-200": props.active, "border-transparent hover:bg-base-200": !props.active }}
      onClick={() => { props.onSelect(); }}
    >
      <RankSeal rank={props.rank} size={36} />
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-semibold"><RiotIdText riotId={props.riotId} /></span>
        <span class="block truncate text-[11.5px] tabular-nums text-muted">
          {rankLabel(props.rank)}<Show when={props.rank}>{(rank) => ` · ${String(rank().lp)} LP`}</Show>
        </span>
      </span>
    </button>
  );
}

function RankBlock(props: { readonly queue: string; readonly rank: Rank | null }): JSX.Element {
  return (
    <div class="flex items-center gap-3">
      <RankSeal rank={props.rank} size={60} />
      <div>
        <div class="scio-label text-muted">{props.queue}</div>
        <div class="font-display text-[17px] font-bold">{rankLabel(props.rank)}</div>
        <Show when={props.rank}>
          {(rank) => (
            <div class="text-[12.5px] tabular-nums text-muted">
              {String(rank().lp)} LP{rankWinRate(rank())} · {String(rank().wins)} V · {String(rank().losses)} D
            </div>
          )}
        </Show>
      </div>
    </div>
  );
}

function GamesSummary(props: { readonly games: readonly ProfileGame[] }): JSX.Element {
  const wins = (): number => props.games.filter((game) => game.outcome === "win").length;
  const losses = (): number => props.games.filter((game) => game.outcome === "loss").length;
  const kda = (): string => {
    const total = props.games.reduce((sum, game) => ({ ka: sum.ka + game.kills + game.assists, d: sum.d + game.deaths }), { ka: 0, d: 0 });
    return (total.ka / Math.max(total.d, 1)).toFixed(1).replace(".", ",");
  };
  return (
    <span class="text-[13px] tabular-nums">
      <b class="text-success">{String(wins())} V</b> · <b class="text-error">{String(losses())} D</b>
      <Show when={wins() + losses() > 0}> · {formatWinRate(wins() / (wins() + losses()))} WR</Show> · KDA {kda()}
    </span>
  );
}

function GameRow(props: { readonly game: ProfileGame; readonly debriefId: number | null; readonly onOpen: (matchId: number) => void }): JSX.Element {
  const champion = (): string => props.game.champion === "" ? t("Champion inconnu") : props.game.champion;
  const body = (): JSX.Element => (
    <>
      <GameIcon src={championIconUrl(props.game.champion)} label={champion()} size={34} round />
      <span class="min-w-0 flex-1">
        <span class="flex items-center gap-2 truncate text-[13px] font-semibold">
          {champion()}
          <Show when={props.debriefId !== null}>
            <span class="rounded-md border border-frame px-1.5 text-[11px] font-medium">{t("débrief")}</span>
          </Show>
        </span>
        <span class="block truncate text-[11.5px] tabular-nums text-muted">
          {formatModeLabel(props.game.mode)} · {dayLabel(props.game.endedAtMs, new Date())} {hourOf(props.game.endedAtMs)} · {formatGameTime(props.game.durationSec)}
        </span>
      </span>
      <span class="shrink-0 text-right">
        <span class="block text-[12.5px] font-semibold tabular-nums">{formatKda(props.game)}</span>
        <span class={`block text-[11.5px] font-semibold ${OUTCOME_TONES[props.game.outcome]}`}>{t(OUTCOME_LABELS[props.game.outcome])}</span>
      </span>
    </>
  );
  return (
    <Show when={props.debriefId} fallback={<div class="flex items-center gap-2.5 px-2.5 py-2">{body()}</div>}>
      {(matchId) => (
        <button
          type="button"
          title={t("Ouvrir le débrief")}
          class="flex w-full items-center gap-2.5 rounded-[10px] px-2.5 py-2 text-left transition-colors hover:bg-base-200"
          onClick={() => { props.onOpen(matchId()); }}
        >
          {body()}
        </button>
      )}
    </Show>
  );
}

function ProfileSheet(props: { readonly profile: PlayerProfile; readonly debriefIds: ReadonlyMap<number, number>; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  return (
    <>
      <h2 class="font-display text-[26px] font-bold"><RiotIdText riotId={props.profile.riotId} /></h2>
      <div class="mt-4 mb-5 flex flex-wrap gap-x-11 gap-y-4">
        <RankBlock queue={t("Solo/Duo")} rank={props.profile.solo} />
        <RankBlock queue={t("Flex")} rank={props.profile.flex} />
      </div>
      <div class="flex flex-wrap items-baseline gap-3 border-t border-line pt-3">
        <span class="scio-label text-muted">{t("Dernières parties")}</span>
        <Show when={props.profile.games.length > 0}><GamesSummary games={props.profile.games} /></Show>
      </div>
      <div class="-mx-2.5 mt-1.5">
        <For each={props.profile.games} fallback={<p class="px-2.5 py-6 text-sm text-muted">{t("Aucune partie récente dans le client.")}</p>}>
          {(game) => <GameRow game={game} debriefId={props.debriefIds.get(game.gameId) ?? null} onOpen={props.onOpenDebrief} />}
        </For>
      </div>
    </>
  );
}

function ProfilePane(props: { readonly state: ProfileState; readonly debriefIds: ReadonlyMap<number, number>; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  return (
    <Switch fallback={<p class="py-6 text-sm text-muted">{t("Lecture du profil…")}</p>}>
      <Match when={props.state.kind === "error" ? props.state : undefined}>
        {(error) => <p class="py-6 text-sm text-muted">{error().message}</p>}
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
    <div class="-mt-3.5 -mr-5 -mb-3.5 -ml-7 grid h-[calc(100%+1.75rem)] grid-cols-[290px_minmax(0,1fr)] max-[999px]:grid-cols-[250px_minmax(0,1fr)]">
      <aside class="flex min-h-0 flex-col border-r border-line">
        <div class="flex items-center gap-2 px-3.5 pt-3.5 pb-1.5">
          <input
            class="input input-sm h-[32px] min-w-0 flex-1 rounded-[10px]"
            placeholder={t("Nom#TAG")}
            aria-label={t("Riot ID du joueur")}
            value={draft()}
            onInput={(event) => { setDraft(event.currentTarget.value); }}
            onKeyDown={(event) => { if (event.key === "Enter") { search(); } }}
          />
          <button type="button" class="btn btn-sm border-0 bg-signal text-signal-ink" onClick={search}>{t("Chercher")}</button>
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
          <h2 class="scio-label px-2.5 pt-3 pb-1.5">{t("Toi")}</h2>
          <Show when={me.state === "ready" ? me() : undefined} fallback={<p class="px-2.5 text-[12.5px] text-muted">{me.state === "errored" ? errorText(me.error) : t("Lecture…")}</p>}>
            {(mine) => <PlayerRow riotId={mine().riotId} rank={myRank()} active={target() === null} onSelect={() => { setTarget(null); }} />}
          </Show>
          <Show when={recents().length > 0}>
            <h2 class="scio-label px-2.5 pt-4 pb-1.5">{t("Récents")}</h2>
            <For each={recents()}>
              {(player) => (
                <PlayerRow
                  riotId={player.riotId} rank={player.solo}
                  active={target()?.toLowerCase() === player.riotId.toLowerCase()}
                  onSelect={() => { setTarget(player.riotId); }}
                />
              )}
            </For>
          </Show>
        </div>
      </aside>
      <div class="min-h-0 overflow-y-auto px-[26px] py-[22px]">
        <ProfilePane state={shown()} debriefIds={debriefIds()} onOpenDebrief={props.onOpenDebrief} />
      </div>
    </div>
  );
}
