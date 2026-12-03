import { Show, type JSX } from "solid-js";

import { formatPercent } from "../shared/format";
import { createNoteState, MAX_NOTE_LENGTH } from "../shared/MatchupNote";
import type { WinRate } from "../shared/memory-types";
import { runeEffect, runeIconUrl, runeIdByName } from "../shared/runes";
import type { InGameState, MatchDecision, PlayerSnapshot } from "../shared/types";

interface Duel {
  readonly local: string;
  readonly opponent: PlayerSnapshot;
}

function laneDuel(game: InGameState, decision: MatchDecision): Duel | null {
  const lane = decision.gold.laneDiff;
  const opponent = game.players.find((player) => !player.isLocalPlayer && player.champion === lane?.opponentChampion);
  return lane === null || opponent === undefined ? null : { local: lane.localChampion, opponent };
}

function RuneLine(props: { readonly name: string; readonly detail: string | null; readonly size: number }): JSX.Element {
  const id = (): number | null => runeIdByName(props.name);
  const icon = (): string | null => {
    const rune = id();
    return rune === null ? null : runeIconUrl(rune);
  };
  const detail = (): string | null => {
    const rune = id();
    return props.detail ?? (rune === null ? null : runeEffect(rune));
  };

  return (
    <div class="flex items-center gap-2.5 py-[5px]">
      <span class="flex w-7 shrink-0 justify-center">
        <Show when={icon()}>
          {(src) => <img src={src()} alt="" draggable={false} style={{ width: `${String(props.size)}px`, height: `${String(props.size)}px` }} />}
        </Show>
      </span>
      <span class="min-w-0 leading-tight">
        <span class="block truncate text-[13px] font-semibold">{props.name}</span>
        <Show when={detail()}>{(text) => <span class="block truncate text-[11.5px] text-muted">{text()}</span>}</Show>
      </span>
    </div>
  );
}

function Stat(props: { readonly value: string; readonly label: string }): JSX.Element {
  return (
    <div>
      <b class="block font-display text-xl font-bold tabular-nums">{props.value}</b>
      <span class="text-[11.5px] text-muted">{props.label}</span>
    </div>
  );
}

function NoteField(props: { readonly champion: string; readonly opponent: string }): JSX.Element {
  const note = createNoteState(() => ({ champion: props.champion, opponent: props.opponent }));

  return (
    <label class="mt-2.5 block">
      <span class="text-[11.5px] text-muted">Ta note</span>
      <textarea
        class="w-full resize-none rounded-lg bg-transparent px-0 py-1 text-[13px] leading-snug text-base-content/70 outline-none placeholder:text-muted focus:bg-panel focus:px-2"
        rows={2}
        maxLength={MAX_NOTE_LENGTH}
        aria-label={`Note ${props.champion} vs ${props.opponent}`}
        placeholder="Ce qu'il faut retenir sur ce duel…"
        disabled={note.loading()}
        value={note.draft()}
        onInput={(event) => { note.edit(event.currentTarget.value); }}
        onBlur={() => { note.save(); }}
      />
      <Show when={note.failed() ? note.status() : null}>{(text) => <span class="block text-xs text-error" role="status">{text()}</span>}</Show>
    </label>
  );
}

export function LaneOpponent(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision;
  readonly matchups: readonly WinRate[];
}): JSX.Element {
  const duel = (): Duel | null => laneDuel(props.game, props.decision);

  return (
    <Show when={duel()}>
      {(current) => {
        const record = (): WinRate | undefined =>
          props.matchups.find((entry) => entry.champion === current().local && entry.subject === current().opponent.champion && entry.games > 0);
        return (
          <section class="mt-[18px] border-t border-line pt-4">
            <h2 class="scio-label mb-2">Face à {current().opponent.champion}</h2>
            <Show when={current().opponent.keystoneRune}>{(name) => <RuneLine name={name()} detail={null} size={28} />}</Show>
            <Show when={current().opponent.secondaryRuneTree}>{(name) => <RuneLine name={name()} detail="Arbre secondaire" size={22} />}</Show>
            <Show when={props.decision.laneWinRate !== null || record() !== undefined}>
              <div class="mt-2.5 grid grid-cols-2 gap-3">
                <Show when={props.decision.laneWinRate}>{(rate) => <Stat value={formatPercent(rate())} label={`${current().local} gagne ce duel`} />}</Show>
                <Show when={record()}>
                  {(entry) => <Stat value={`${String(entry().wins)} – ${String(entry().games - entry().wins)}`} label="Ton bilan dans ce duel" />}
                </Show>
              </div>
            </Show>
            <NoteField champion={current().local} opponent={current().opponent.champion} />
          </section>
        );
      }}
    </Show>
  );
}
