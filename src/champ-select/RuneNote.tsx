import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { findWinRate } from "../shared/memory";
import type { StatGroup } from "../shared/memory-types";

function Record(props: { readonly wins: number; readonly games: number }): JSX.Element {
  return (
    <span class="ml-auto text-xs font-normal text-muted tabular-nums">
      {t("Ton bilan")} <b class="font-bold text-info">{props.wins}V</b> – <b class="font-bold text-error">{props.games - props.wins}D</b>
    </span>
  );
}

export function NoteFooter(props: {
  readonly opponent: string;
  readonly champion: string;
  readonly stats: StatGroup;
  readonly onOpen: () => void;
}): JSX.Element {
  const record = (): ReturnType<typeof findWinRate> => findWinRate(props.stats.matchups, props.champion, props.opponent);
  return (
    <div class="mx-4 mt-2.5 flex items-center gap-2.5 border-t border-line pt-2.5 text-[13px] font-semibold text-base-content/70">
      <button
        type="button"
        class="inline-flex items-center gap-2.5 transition-colors hover:text-base-content"
        onClick={() => { props.onOpen(); }}
      >
        <Icon name="note" size={14} />
        {t("Note sur")} {props.opponent}
      </button>
      <Show when={record()}>
        {(rate) => (
          <Show when={rate().games > 0}>
            <Record wins={rate().wins} games={rate().games} />
          </Show>
        )}
      </Show>
    </div>
  );
}
