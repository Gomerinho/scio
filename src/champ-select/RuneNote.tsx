import { createResource, createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { fetchMatchupNote } from "../shared/ipc-memory";
import { findWinRate } from "../shared/memory";
import type { StatGroup } from "../shared/memory-types";
import { MatchupNoteEditor } from "../shared/MatchupNote";

function Record(props: { readonly wins: number; readonly games: number }): JSX.Element {
  return (
    <span class="shrink-0 text-xs font-normal text-muted tabular-nums">
      {t("Ton bilan")} <b class="font-bold text-info">{props.wins}V</b> – <b class="font-bold text-error">{props.games - props.wins}D</b>
    </span>
  );
}

export function NoteFooter(props: {
  readonly opponent: string;
  readonly champion: string;
  readonly stats: StatGroup;
}): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const [note, { mutate }] = createResource(
    () => ({ champion: props.champion, opponent: props.opponent }),
    (pair) => fetchMatchupNote(pair.champion, pair.opponent).catch(() => ""),
  );
  const record = (): ReturnType<typeof findWinRate> => findWinRate(props.stats.matchups, props.champion, props.opponent);
  const text = (): string => note.latest?.trim() ?? "";
  return (
    <>
      <Show when={open()}>
        <div class="absolute inset-x-2 bottom-12 z-20 rounded-[10px] border border-frame bg-base-200 pb-3">
          <MatchupNoteEditor
            champion={props.champion}
            opponent={props.opponent}
            onDraft={(draft) => { mutate(draft); }}
            onClose={() => { setOpen(false); }}
          />
        </div>
      </Show>
      <div class="mx-4 mt-auto flex items-center gap-2.5 border-t border-line pt-2.5 text-[13px] text-base-content/70">
        <button
          type="button"
          class="inline-flex min-w-0 flex-1 items-center gap-2.5 text-left transition-colors hover:text-base-content"
          aria-expanded={open()}
          title={text() === "" ? undefined : text()}
          onClick={() => { setOpen(!open()); }}
        >
          <Icon name="note" size={14} />
          <Show when={text() !== ""} fallback={<span class="truncate font-semibold">{t("Note sur")} {props.opponent}</span>}>
            <span class="truncate text-base-content">{text()}</span>
          </Show>
        </button>
        <Show when={record()}>
          {(rate) => (
            <Show when={rate().games > 0}>
              <Record wins={rate().wins} games={rate().games} />
            </Show>
          )}
        </Show>
      </div>
    </>
  );
}
