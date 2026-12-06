import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { RUNE_TREES, runeIconUrl, runeName, STAT_SHARD_ROWS } from "../shared/runes";
import type { AdaptedRunePage, ChampSelectState, RunePageRecommendation, StatGroup } from "../shared/types";
import { WhyLine } from "./BuildCard";
import { NoteFooter } from "./RuneNote";

type Rows = readonly (readonly number[])[];
const ROW_FIT_PX = 120;

function RuneRows(props: {
  readonly rows: Rows;
  readonly size: number;
  readonly isSelected: (rowIdx: number, id: number) => boolean;
  readonly justify?: "between" | "start";
}): JSX.Element {
  return (
    <For each={props.rows}>
      {(row, rowIdx) => (
        <div class="flex items-center" classList={{ "justify-between": props.justify !== "start", "justify-start gap-3.5": props.justify === "start" }}>
          <For each={row}>
            {(id) => (
              <GameIcon
                src={runeIconUrl(id)}
                label={runeName(id)}
                size={Math.min(props.size, Math.floor(ROW_FIT_PX / row.length))}
                round
                title={runeName(id)}
                class={props.isSelected(rowIdx(), id) ? "bg-base-100! ring-[1.5px] ring-base-content/75" : "opacity-[0.22] grayscale"}
              />
            )}
          </For>
        </div>
      )}
    </For>
  );
}

function StyleHeader(props: { readonly styleId: number }): JSX.Element {
  return (
    <div class="mb-2.5 flex items-center gap-[7px] text-sm font-semibold">
      <GameIcon src={runeIconUrl(props.styleId)} label={runeName(props.styleId)} size={20} round class="bg-transparent!" />
      {runeName(props.styleId)}
    </div>
  );
}

function RuneTrees(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const primaryRows = (): Rows => RUNE_TREES[props.page.primaryStyleId] ?? [];
  const primaryChosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(0, 4));
  const subRows = (): Rows => (RUNE_TREES[props.page.subStyleId] ?? []).slice(1);
  const subChosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(4, 6));
  return (
    <div class="grid grid-cols-2 gap-3 px-4 pt-3 lg:gap-[18px]">
      <div class="flex flex-col gap-2">
        <StyleHeader styleId={props.page.primaryStyleId} />
        <RuneRows rows={primaryRows().slice(0, 1)} size={40} isSelected={(_, id) => primaryChosen().has(id)} />
        <RuneRows rows={primaryRows().slice(1)} size={28} isSelected={(_, id) => primaryChosen().has(id)} />
      </div>
      <div class="flex flex-col gap-2">
        <StyleHeader styleId={props.page.subStyleId} />
        <RuneRows rows={subRows()} size={25} isSelected={(_, id) => subChosen().has(id)} />
        <div class="mt-0.5 flex flex-col gap-1.5 border-t border-line pt-2">
          <RuneRows rows={STAT_SHARD_ROWS} size={18} justify="start" isSelected={(rowIdx, id) => props.page.statShardIds[rowIdx] === id} />
        </div>
      </div>
    </div>
  );
}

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
          title={`${runeName(adapted.page.selectedPerkIds[0] ?? 0)} · ${runeName(adapted.page.subStyleId)}${adapted.page.matchupSpecific ? ` · ${t("Spécifique au matchup")}` : ""}`}
          onClick={() => { props.onSelect(idx()); }}
        >
          <Show when={adapted.page.selectedPerkIds[0]}>
            {(keystone) => <GameIcon src={runeIconUrl(keystone())} label={runeName(keystone())} size={18} round title={runeName(keystone())} class="-ml-1 bg-transparent!" />}
          </Show>
          <GameIcon src={runeIconUrl(adapted.page.subStyleId)} label={runeName(adapted.page.subStyleId)} size={14} round class="bg-transparent! opacity-80" />
          <Show when={adapted.page.games > 0}>
            <span class="tabular-nums">{formatWinRate(adapted.page.winRate)}</span>
          </Show>
        </button>
      )}
    </For>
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
  const active = (): AdaptedRunePage | null => props.runePages[props.selectedIdx] ?? props.runePages[0] ?? null;
  return (
    <div class="scio-panel relative flex min-w-0 flex-col pb-3.5">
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
        {(opponent) => <NoteFooter opponent={opponent()} champion={props.state.localChampion} stats={props.stats} />}
      </Show>
    </div>
  );
}
