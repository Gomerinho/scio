import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import { Triangle } from "../shared/Triangle";
import type { MatchOutcome } from "../shared/types";

export function DuelNote(props: { readonly champion: string; readonly opponent: string; readonly outcomes: readonly MatchOutcome[] }): JSX.Element {
  return (
    <div>
      <MatchupNoteEditor champion={props.champion} opponent={props.opponent} />
      <Show when={props.outcomes.length > 0}>
        <p class="mt-3 flex items-center gap-3 text-muted">
          {t("Tes derniers duels")}
          <For each={props.outcomes}>
            {(outcome) => <span class="inline-flex items-center gap-1 font-semibold text-base-content"><Triangle up={outcome === "win"} class={outcome === "win" ? "text-info" : "text-error"} />{outcome === "win" ? "V" : "D"}</span>}
          </For>
        </p>
      </Show>
    </div>
  );
}
