import { Show, type JSX } from "solid-js";

import { formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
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
    <div class="flex items-center gap-3">
      <span class="grid w-8 shrink-0 place-items-center">
        <Show when={icon()}>{(src) => <img src={src()} alt="" draggable={false} width={props.size} height={props.size} />}</Show>
      </span>
      <span class="min-w-0">
        <span class="block truncate font-semibold">{props.name}</span>
        <Show when={detail()}>{(text) => <span class="block truncate text-xs text-muted">{text()}</span>}</Show>
      </span>
    </div>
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
              <section class="space-y-4">
                <div>
                  <h2 class="text-lg font-semibold">{t("Face à")} {current().opponent.champion}</h2>
                  <p class="mt-1 text-muted empty:hidden">{text()}</p>
                </div>
                <Show when={current().opponent.keystoneRune}>{(name) => <RuneLine name={name()} detail={null} size={32} />}</Show>
                <Show when={current().opponent.secondaryRuneTree}>{(name) => <RuneLine name={name()} detail={t("Arbre secondaire")} size={24} />}</Show>
              </section>
            </Show>
            <MatchupNoteEditor champion={current().local} opponent={current().opponent.champion} />
          </>
        );
      }}
    </Show>
  );
}
