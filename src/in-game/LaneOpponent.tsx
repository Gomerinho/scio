import { createMemo, createResource, createSignal, Show, type JSX } from "solid-js";

import { formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import { fetchMatchupNote } from "../shared/ipc";
import { MatchupNoteEditor, type NotePair } from "../shared/MatchupNote";
import type { WinRate } from "../shared/memory-types";
import { runeIconUrl, runeIdByName } from "../shared/runes";
import type { InGameState, MatchDecision, PlayerSnapshot } from "../shared/types";

const LINK = "font-semibold underline decoration-muted underline-offset-4 hover:decoration-base-content";

function Keystone(props: { readonly name: string }): JSX.Element {
  const icon = (): string | null => {
    const rune = runeIdByName(props.name);
    return rune === null ? null : runeIconUrl(rune);
  };
  return (
    <p class="mt-1 flex items-center gap-2">
      <Show when={icon()}>{(src) => <img src={src()} alt="" draggable={false} width={24} height={24} />}</Show>
      {props.name}
    </p>
  );
}

function duelText(local: string, rate: number | null, record: WinRate | undefined): string {
  const parts = [
    rate === null ? null : `${local} ${t("gagne ce duel")} ${formatPercent(rate)} ${t("du temps")}`,
    record === undefined ? null : `${t("toi")}, ${String(record.wins)} ${t("sur")} ${String(record.games)}`,
  ].filter((part) => part !== null);
  return parts.length === 0 ? "" : `${parts.join(" ; ")}.`;
}

function MatchupNote(props: NotePair): JSX.Element {
  const pair = createMemo<NotePair | null>(
    () => ({ champion: props.champion, opponent: props.opponent }),
    null,
    { equals: (a, b) => a?.champion === b?.champion && a?.opponent === b?.opponent },
  );
  const [note, { mutate }] = createResource(pair, (current) => fetchMatchupNote(current.champion, current.opponent).catch(() => ""));
  const [editing, setEditing] = createSignal(false);
  return (
    <Show
      when={editing()}
      fallback={
        <div>
          <p class="line-clamp-4 break-words empty:hidden">{note.latest}</p>
          <button type="button" class={LINK} onClick={() => { setEditing(true); }}>
            {(note.latest ?? "") === "" ? `${t("Ajouter une note contre")} ${props.opponent}` : t("Modifier ta note")}
          </button>
        </div>
      }
    >
      <MatchupNoteEditor champion={props.champion} opponent={props.opponent} onDraft={(draft) => { mutate(draft); }} onClose={() => { setEditing(false); }} />
    </Show>
  );
}

export function LaneOpponent(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly matchups: readonly WinRate[];
}): JSX.Element {
  const lane = (): NonNullable<MatchDecision["gold"]["laneDiff"]> | null => props.decision?.gold.laneDiff ?? null;
  return (
    <Show when={lane()}>
      {(duel) => {
        const opponent = (): PlayerSnapshot | undefined => props.game.players.find((player) => !player.isLocalPlayer && player.champion === duel().opponentChampion);
        const record = (): WinRate | undefined =>
          props.matchups.find((entry) => entry.champion === duel().localChampion && entry.subject === duel().opponentChampion && entry.games > 0);
        return (
          <section class="space-y-2">
            <div>
              <h2 class="font-semibold">{t("Face à")} {duel().opponentChampion}</h2>
              <p class="text-muted empty:hidden">{duelText(duel().localChampion, props.decision?.laneWinRate ?? null, record())}</p>
              <Show when={opponent()?.keystoneRune}>{(name) => <Keystone name={name()} />}</Show>
            </div>
            <MatchupNote champion={duel().localChampion} opponent={duel().opponentChampion} />
          </section>
        );
      }}
    </Show>
  );
}
