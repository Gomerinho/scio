import { createSignal, For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { MatchRecord, Rank, ScoreLine } from "../shared/memory-types";
import { rankLabel, RankSeal, RiotIdText } from "../shared/RankSeal";
import { tipOn } from "../shared/tip";

export interface KnownPlayer { readonly riotId: string; readonly solo: Rank | null }

const RIOT_ID = /^[^#]*[^#\s][^#]*#[^#]*[^#\s][^#]*$/u;
const sameId = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();

export function PlayerSearch(props: { readonly onSearch: (riotId: string) => void }): JSX.Element {
  const [draft, setDraft] = createSignal("");
  const [invalid, setInvalid] = createSignal(false);
  const search = (): void => {
    const riotId = draft().trim();
    setInvalid(!RIOT_ID.test(riotId));
    if (!invalid()) { props.onSearch(riotId); }
  };
  return (
    <form class="max-w-[440px]" onSubmit={(event) => { event.preventDefault(); search(); }}>
      <div class="flex gap-2">
        <input
          class="h-9 min-w-0 flex-1 rounded-sm border bg-panel px-3 placeholder:text-muted" classList={{ "border-frame": !invalid(), "border-warning": invalid() }}
          placeholder="Nom#TAG" aria-label={t("Riot ID du joueur")} aria-describedby="riot-id-help" aria-invalid={invalid()}
          spellcheck={false} autocomplete="off" value={draft()}
          onInput={(event) => { setDraft(event.currentTarget.value); setInvalid(false); }}
        />
        <button type="submit" class="h-9 rounded-sm bg-base-300 px-4 font-semibold hover:bg-frame">{t("Chercher")}</button>
      </div>
      <p id="riot-id-help" class="mt-2 text-xs" classList={{ "text-muted": !invalid(), "text-warning": invalid() }} role="status">
        {invalid() ? t("Il manque le nom ou le tag, par exemple Ahri#EUW.") : t("Nom et tag d'un joueur de ton serveur, par exemple Ahri#EUW.")}
      </p>
    </form>
  );
}

function PlayerTab(props: { readonly player: KnownPlayer; readonly active: boolean; readonly onSelect: () => void }): JSX.Element {
  return (
    <button
      type="button" aria-pressed={props.active} title={rankLabel(props.player.solo)}
      class="inline-flex h-9 max-w-full items-center gap-2 rounded-sm px-2" classList={{ "bg-base-300 font-semibold": props.active, "text-muted hover:bg-line hover:text-base-content": !props.active }}
      onClick={() => { props.onSelect(); }}
    >
      <RankSeal rank={props.player.solo} size={24} />
      <span class="truncate"><RiotIdText riotId={props.player.riotId} /></span>
    </button>
  );
}

function MetPlayer(props: { readonly line: ScoreLine; readonly active: boolean; readonly onSelect: () => void }): JSX.Element {
  const tip = tipOn(() => <><b class="font-semibold">{props.line.riotId}</b><span class="block text-base-content/70">{props.line.champion}, {props.line.ally ? t("ton équipe") : t("adversaire")}</span></>);
  return (
    <button
      type="button" aria-pressed={props.active} aria-label={`${props.line.riotId}, ${props.line.champion}`}
      class="block rounded-full" classList={{ "outline-2 outline-offset-2 outline-base-content": props.active }}
      onClick={() => { props.onSelect(); }} {...tip}
    >
      <GameIcon src={championIconUrl(props.line.champion)} label={props.line.champion} title="" size={36} round />
    </button>
  );
}

export function KnownPlayers(props: {
  readonly me: KnownPlayer | null;
  readonly recents: readonly KnownPlayer[];
  readonly lastGame: MatchRecord | undefined;
  readonly target: string | null;
  readonly onSelect: (riotId: string | null) => void;
}): JSX.Element {
  const isTarget = (riotId: string): boolean => props.target !== null && sameId(props.target, riotId);
  const others = (): readonly KnownPlayer[] => props.recents.filter((player) => props.me === null || !sameId(player.riotId, props.me.riotId));
  const met = (ally: boolean): readonly ScoreLine[] =>
    props.lastGame?.timeline.scoreboard.filter((line) => !line.local && line.ally === ally && RIOT_ID.test(line.riotId)) ?? [];
  return (
    <>
      <Show when={props.me !== null || others().length > 0}>
        <div class="-mx-2 flex flex-wrap items-center gap-1">
          <Show when={props.me}>{(me) => <PlayerTab player={me()} active={props.target === null || isTarget(me().riotId)} onSelect={() => { props.onSelect(null); }} />}</Show>
          <For each={others()}>{(player) => <PlayerTab player={player} active={isTarget(player.riotId)} onSelect={() => { props.onSelect(player.riotId); }} />}</For>
        </div>
      </Show>
      <Show when={met(true).length + met(false).length > 0}>
        <div>
          <h2 class="text-xs text-muted">{t("Joueurs de ta dernière partie")}</h2>
          <div class="mt-2 flex flex-wrap gap-x-6 gap-y-2">
            <For each={[met(true), met(false)]}>
              {(team) => <div class="flex gap-2"><For each={team}>{(line) => <MetPlayer line={line} active={isTarget(line.riotId)} onSelect={() => { props.onSelect(line.riotId); }} />}</For></div>}
            </For>
          </div>
        </div>
      </Show>
    </>
  );
}
