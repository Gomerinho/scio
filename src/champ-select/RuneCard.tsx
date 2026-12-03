import { createSignal, For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import type { StatGroup } from "../shared/memory-types";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import { runeIconUrl, runeName } from "../shared/runes";
import type { AdaptedRunePage, ChampSelectState } from "../shared/types";
import { NoteFooter } from "./RuneNote";
import { RuneTrees } from "./RuneTrees";

function RunePills(props: {
  readonly pages: readonly AdaptedRunePage[];
  readonly selectedIdx: number;
  readonly onSelect: (idx: number) => void;
}): JSX.Element {
  return (
    <For each={props.pages}>
      {(adapted, idx) => (
        <button
          type="button"
          class="inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-semibold transition-colors"
          classList={{
            "border-frame bg-base-300 text-base-content": props.selectedIdx === idx(),
            "border-line bg-base-200 text-base-content/70 hover:text-base-content": props.selectedIdx !== idx(),
          }}
          aria-pressed={props.selectedIdx === idx()}
          title={adapted.page.matchupSpecific ? t("Spécifique au matchup") : undefined}
          onClick={() => { props.onSelect(idx()); }}
        >
          <Show when={adapted.page.selectedPerkIds[0]}>
            {(keystone) => (
              <GameIcon
                src={runeIconUrl(keystone())}
                label={runeName(keystone())}
                size={18}
                round
                title={runeName(keystone())}
                class="-ml-1 bg-transparent!"
              />
            )}
          </Show>
          <Show when={adapted.page.games > 0}>
            <span class="tabular-nums">{formatWinRate(adapted.page.winRate)}</span>
          </Show>
        </button>
      )}
    </For>
  );
}

function WhyLine(props: { readonly text: string }): JSX.Element {
  const split = (): number => props.text.indexOf(" : ");
  return (
    <p class="px-4 pt-2.5 text-xs leading-relaxed text-base-content/70">
      <Show when={split() >= 0} fallback={<span class="font-semibold text-signal">{props.text}</span>}>
        <b class="font-semibold text-signal">{props.text.slice(0, split())}</b>
        {` : ${props.text.slice(split() + 3)}`}
      </Show>
    </p>
  );
}

export function RuneCard(props: {
  readonly state: ChampSelectState;
  readonly runePages: readonly AdaptedRunePage[];
  readonly selectedIdx: number;
  readonly opponent: string | null;
  readonly stats: StatGroup;
  readonly onSelect: (idx: number) => void;
}): JSX.Element {
  const [noteOpen, setNoteOpen] = createSignal(false);
  const active = (): AdaptedRunePage | null => props.runePages[props.selectedIdx] ?? props.runePages[0] ?? null;
  return (
    <div class="scio-panel flex min-w-0 flex-col pb-3.5">
      <Show
        when={!noteOpen()}
        fallback={
          <Show when={props.opponent}>
            {(opponent) => (
              <MatchupNoteEditor
                champion={props.state.localChampion}
                opponent={opponent()}
                onClose={() => { setNoteOpen(false); }}
              />
            )}
          </Show>
        }
      >
        <div class="flex flex-wrap items-center gap-1.5 px-4 pt-3.5">
          <span class="scio-label mr-0.5 text-base-content/70">{t("Runes")}</span>
          <RunePills pages={props.runePages} selectedIdx={props.selectedIdx} onSelect={props.onSelect} />
        </div>
        <Show when={active()} fallback={<p class="px-4 pt-3 text-sm text-base-content/60">{props.state.runePageName}</p>}>
          {(adapted) => (
            <>
              <RuneTrees page={adapted().page} />
              <Show when={adapted().adaptations[0]}>{(text) => <WhyLine text={text()} />}</Show>
            </>
          )}
        </Show>
        <Show when={props.opponent}>
          {(opponent) => (
            <NoteFooter
              opponent={opponent()}
              champion={props.state.localChampion}
              stats={props.stats}
              onOpen={() => { setNoteOpen(true); }}
            />
          )}
        </Show>
      </Show>
    </div>
  );
}
