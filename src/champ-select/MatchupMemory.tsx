import { Show, type JSX } from "solid-js";

import { formatGamesCount, formatWinRatio } from "../shared/format";
import { findWinRate } from "../shared/memory";
import type { StatGroup, WinRate } from "../shared/memory-types";
import { MatchupNoteEditor } from "../shared/MatchupNote";

function rateText(label: string, rate: WinRate | null): string | null {
  return rate === null ? null : `${label} ${formatWinRatio(rate.wins, rate.games)} (${formatGamesCount(rate.games)})`;
}

export function MatchupMemory(props: {
  readonly champion: string;
  readonly opponent: string;
  readonly stats: StatGroup;
}): JSX.Element {
  const summary = (): string =>
    [
      rateText(props.champion, findWinRate(props.stats.champions, props.champion)),
      rateText(`vs ${props.opponent}`, findWinRate(props.stats.matchups, props.champion, props.opponent)),
    ]
      .filter((part) => part !== null)
      .join(" · ");

  return (
    <div class="space-y-2">
      <Show when={summary().length > 0}>
        <p class="text-xs text-muted">Tes stats : {summary()}</p>
      </Show>
      <MatchupNoteEditor champion={props.champion} opponent={props.opponent} />
    </div>
  );
}
