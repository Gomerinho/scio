import { For, Show, type JSX } from "solid-js";

import { plainList } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { runeSegments } from "../shared/rune-choice";
import { RUNE_TREES, runeIconUrl, runeName, STAT_SHARD_ROWS } from "../shared/runes";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { AdaptedRunePage, ChampSelectState, RunePageRecommendation } from "../shared/types";

type Rows = readonly (readonly number[])[];

function RuneRows(props: { readonly rows: Rows; readonly size: number; readonly isSelected: (rowIdx: number, id: number) => boolean }): JSX.Element {
  return (
    <div class="space-y-2">
      <For each={props.rows}>
        {(row, rowIdx) => (
          <div class="flex items-center gap-1 @min-[900px]:gap-2">
            <For each={row}>
              {(id) => (
                <GameIcon
                  src={runeIconUrl(id)} label={runeName(id)} size={props.size} round title={runeName(id)}
                  class={props.isSelected(rowIdx(), id) ? "bg-base-300! ring-2 ring-base-content" : "opacity-60 grayscale"}
                />
              )}
            </For>
          </div>
        )}
      </For>
    </div>
  );
}

function RuneTrees(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const primaryRows = (): Rows => RUNE_TREES[props.page.primaryStyleId] ?? [];
  const primaryChosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(0, 4));
  const keystoneSize = (): number => ((primaryRows()[0]?.length ?? 0) > 3 ? 30 : 36);
  const subRows = (): Rows => (RUNE_TREES[props.page.subStyleId] ?? []).slice(1);
  const subChosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(4, 6));
  return (
    <div class="mt-3 flex justify-between gap-2">
      <div class="space-y-2">
        <h3 class="text-xs text-muted">{runeName(props.page.primaryStyleId)}</h3>
        <RuneRows rows={primaryRows().slice(0, 1)} size={keystoneSize()} isSelected={(_, id) => primaryChosen().has(id)} />
        <RuneRows rows={primaryRows().slice(1)} size={28} isSelected={(_, id) => primaryChosen().has(id)} />
      </div>
      <div class="space-y-2">
        <h3 class="text-xs text-muted">{runeName(props.page.subStyleId)}</h3>
        <RuneRows rows={subRows()} size={28} isSelected={(_, id) => subChosen().has(id)} />
      </div>
      <div class="space-y-2">
        <h3 class="text-xs text-muted">{t("Fragments")}</h3>
        <RuneRows rows={STAT_SHARD_ROWS} size={24} isSelected={(rowIdx, id) => props.page.statShardIds[rowIdx] === id} />
      </div>
    </div>
  );
}

export function RuneCard(props: {
  readonly state: ChampSelectState;
  readonly runePages: readonly AdaptedRunePage[];
  readonly selectedIdx: number;
  readonly onSelect: (idx: number) => void;
}): JSX.Element {
  const activeIdx = (): number => (props.runePages[props.selectedIdx] === undefined ? 0 : props.selectedIdx);
  return (
    <section>
      <Show when={props.runePages[activeIdx()]} fallback={<><h2 class="text-lg font-semibold">{t("Runes")}</h2><p class="mt-1 text-muted">{props.state.runePageName}</p></>}>
        {(active) => (
          <>
            <h2 class="text-lg font-semibold">{runeName(active().page.selectedPerkIds[0] ?? 0)}</h2>
            <Show when={active().adaptations[0]}>{(text) => <p class="truncate text-xs text-muted" title={plainList(text())}>{plainList(text())}</p>}</Show>
            <Show when={props.runePages.length > 1}>
              <div class="mt-2">
                <SegmentedControl
                  ariaLabel={t("Page de runes")} value={String(activeIdx())} onChange={(id) => { props.onSelect(Number(id)); }}
                  segments={runeSegments(props.runePages)}
                />
              </div>
            </Show>
            <RuneTrees page={active().page} />
          </>
        )}
      </Show>
    </section>
  );
}
