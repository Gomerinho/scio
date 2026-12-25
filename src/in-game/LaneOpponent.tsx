import { Show, type JSX } from "solid-js";

import { formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { WinRate } from "../shared/memory-types";
import { runeIconUrl, runeIdByName } from "../shared/runes";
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

function RuneLine(props: { readonly name: string; readonly size: number }): JSX.Element {
  const icon = (): string | null => {
    const rune = runeIdByName(props.name);
    return rune === null ? null : runeIconUrl(rune);
  };
  return (
    <span class="flex items-center gap-2">
      <Show when={icon()}>{(src) => <img src={src()} alt="" draggable={false} width={props.size} height={props.size} />}</Show>
      {props.name}
    </span>
  );
}

function duelText(local: string, rate: number | null, record: WinRate | undefined): string {
  const parts = [
    rate === null ? null : `${local} ${t("gagne ce duel")} ${formatPercent(rate)} ${t("du temps")}`,
    record === undefined ? null : `${t("toi")}, ${String(record.wins)} ${t("sur")} ${String(record.games)}`,
  ].filter((part) => part !== null);
  return parts.length === 0 ? "" : `${parts.join(" ; ")}.`;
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
        const text = (): string => duelText(current().local, props.decision.laneWinRate, record());
        return (
          <>
            <Show when={text() !== "" || current().opponent.keystoneRune !== null}>
              <section>
                <h2 class="text-lg font-semibold">{t("Face à")} {current().opponent.champion}</h2>
                <p class="mt-1 text-muted empty:hidden">{text()}</p>
                <div class="mt-3 flex flex-wrap items-center gap-x-6 gap-y-2 empty:hidden">
                  <Show when={current().opponent.keystoneRune}>{(name) => <RuneLine name={name()} size={32} />}</Show>
                  <Show when={current().opponent.secondaryRuneTree}>{(name) => <RuneLine name={name()} size={20} />}</Show>
                </div>
              </section>
            </Show>
            <MatchupNoteEditor champion={current().local} opponent={current().opponent.champion} />
          </>
        );
      }}
    </Show>
  );
}
