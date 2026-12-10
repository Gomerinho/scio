import { createSignal, For, Match, onCleanup, Show, Switch, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { fetchLobby } from "../shared/ipc";
import type { Lobby, LobbySeat, Party } from "../shared/memory-types";
import { rankLabel, RankSeal, rankWinRate, RiotIdText } from "../shared/RankSeal";

type LobbyState =
  | { readonly kind: "waiting" }
  | { readonly kind: "unavailable" }
  | { readonly kind: "ready"; readonly lobby: Lobby };

const RETRY_MS = 5000;
const SIZE_WORDS: Readonly<Record<number, string>> = { 2: "Duo", 3: "Trio", 4: "4 ensemble", 5: "5 ensemble" };
const SHAPES = [
  "M5 0.5 9.5 5 5 9.5 0.5 5Z",
  "M5 0.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 1 0 0-8.4Z",
  "M5 0.8 9.4 9H0.6Z",
  "M1 1h8v8H1Z",
] as const;

function partyLabel(party: Party): string {
  const word = t(SIZE_WORDS[party.size] ?? "Groupe");
  return party.size > 3 ? word : `${word} ${String.fromCodePoint(65 + party.id)}`;
}

function bySquad(team: readonly LobbySeat[]): readonly LobbySeat[] {
  const anchor = (seat: LobbySeat, index: number): number =>
    seat.party === null ? index : team.findIndex((other) => other.party?.id === seat.party?.id);
  return team
    .map((seat, index) => ({ seat, key: anchor(seat, index), index }))
    .toSorted((a, b) => a.key - b.key || a.index - b.index)
    .map((entry) => entry.seat);
}

function PartyMark(props: { readonly party: Party }): JSX.Element {
  return (
    <span class="flex shrink-0 items-center gap-1.5 text-[12px] font-medium text-base-content/70">
      <svg viewBox="0 0 10 10" width="9" height="9" aria-hidden="true"><path d={SHAPES[props.party.id % SHAPES.length]} fill="currentColor" /></svg>
      {partyLabel(props.party)}
    </span>
  );
}

function SeatRow(props: { readonly seat: LobbySeat }): JSX.Element {
  const champion = (): string => props.seat.champion === "" ? t("Champion inconnu") : props.seat.champion;
  const detail = (): string => {
    const rank = props.seat.rank;
    return rank === null ? "" : `${String(rank.lp)} LP · ${String(rank.wins)} V · ${String(rank.losses)} D`;
  };
  return (
    <li class="flex items-center gap-2.5 rounded-[10px] px-2 py-[7px]" classList={{ "bg-base-200": props.seat.local }}>
      <GameIcon src={championIconUrl(props.seat.champion)} label={champion()} size={32} round />
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-semibold"><RiotIdText riotId={props.seat.riotId} /></span>
        <span class="flex items-center gap-1.5 text-[11.5px] tabular-nums text-muted" title={detail()}>
          <RankSeal rank={props.seat.rank} size={16} />
          <span class="truncate">{rankLabel(props.seat.rank)}<Show when={props.seat.rank}>{(rank) => rankWinRate(rank())}</Show></span>
        </span>
      </span>
      <Show when={props.seat.party}>{(party) => <PartyMark party={party()} />}</Show>
    </li>
  );
}

function TeamColumn(props: { readonly label: string; readonly team: readonly LobbySeat[] }): JSX.Element {
  return (
    <div class="min-w-0">
      <h3 class="mb-1 px-2 text-[12px] text-muted">{props.label}</h3>
      <ul><For each={bySquad(props.team)}>{(seat) => <SeatRow seat={seat} />}</For></ul>
    </div>
  );
}

export function PlayersBlock(): JSX.Element {
  const [state, setState] = createSignal<LobbyState>({ kind: "waiting" });
  let timer: ReturnType<typeof setTimeout> | undefined;
  let alive = true;
  const load = async (): Promise<void> => {
    const next = await fetchLobby().then(
      (lobby): LobbyState => (lobby === null ? { kind: "waiting" } : { kind: "ready", lobby }),
      (): LobbyState => ({ kind: "unavailable" }),
    );
    if (!alive) { return; }
    setState(next);
    if (next.kind !== "ready") { timer = setTimeout(() => void load(), RETRY_MS); }
  };
  const lobby = (): Lobby | null => {
    const current = state();
    return current.kind === "ready" ? current.lobby : null;
  };
  void load();
  onCleanup(() => { alive = false; clearTimeout(timer); });
  return (
    <section class="border-t border-line pt-5">
      <h2 class="scio-label mb-2">{t("Joueurs")}</h2>
      <Switch>
        <Match when={state().kind === "waiting"}><p class="text-sm text-muted">{t("Rangs et groupes dès que la partie a démarré.")}</p></Match>
        <Match when={state().kind === "unavailable"}><p class="text-sm text-muted">{t("Ouvre le client LoL pour voir les rangs.")}</p></Match>
        <Match when={lobby()}>
          {(ready) => (
            <div class="grid gap-x-6 gap-y-3 lg:grid-cols-2">
              <TeamColumn label={t("Ton équipe")} team={ready().allies} />
              <TeamColumn label={t("Adversaires")} team={ready().enemies} />
            </div>
          )}
        </Match>
      </Switch>
    </section>
  );
}
