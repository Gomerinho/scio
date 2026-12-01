import { For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatModifierPercent, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type { BenchPick } from "../shared/types";

function BenchRow(props: { readonly pick: BenchPick }): JSX.Element {
  return (
    <div
      class="flex items-start gap-3 rounded-sm px-3 py-2"
      classList={{ "bg-accent/10 ring-1 ring-accent/60": props.pick.isCurrent, "bg-base-100 ring-1 ring-line": !props.pick.isCurrent }}
    >
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={38} round />
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="flex items-center gap-1.5">
          <span class="truncate text-sm font-semibold">{props.pick.championName}</span>
          <Show when={props.pick.isCurrent}>
            <span class="text-[10px] font-semibold tracking-wider text-accent">ACTUEL</span>
          </Show>
        </div>
        <div class="flex flex-wrap gap-x-1.5 text-[11px] text-muted tabular-nums">
          <span>Infligés {formatModifierPercent(props.pick.modifiers.dmgDealt)}</span>
          <span>• Subis {formatModifierPercent(props.pick.modifiers.dmgTaken)}</span>
          <Show when={props.pick.winRate !== null}>
            <span>• {formatGamesCount(props.pick.games)}</span>
          </Show>
        </div>
        <For each={props.pick.reasons}>{(reason) => <p class="text-[11px] text-base-content/80">{reason}</p>}</For>
      </div>
      <Show when={props.pick.winRate}>
        {(wr) => (
          <span class="text-sm font-bold tabular-nums" classList={{ "text-success": wr() >= 0.5, "text-warning": wr() < 0.5 }}>
            {formatWinRate(wr())}
          </span>
        )}
      </Show>
    </div>
  );
}

export function BenchPanel(props: { readonly bench: readonly BenchPick[] }): JSX.Element {
  return (
    <Show when={props.bench.length > 0}>
      <div class="scio-panel space-y-3 p-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <span class="scio-label">Banc ARAM</span>
          <span class="text-[11px] text-muted">Conseil uniquement : l'échange reste à ta main dans le client.</span>
        </div>
        <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <For each={props.bench}>{(pick) => <BenchRow pick={pick} />}</For>
        </div>
      </div>
    </Show>
  );
}
