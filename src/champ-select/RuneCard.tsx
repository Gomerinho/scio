import { For, Show, type JSX } from "solid-js";

import { formatWinRate, plainList } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { RUNE_TREES, runeIconUrl, runeName, STAT_SHARD_ROWS } from "../shared/runes";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { AdaptedRunePage, ChampSelectState, RunePageRecommendation } from "../shared/types";

type Rows = readonly (readonly number[])[];

function RuneRows(props: { readonly rows: Rows; readonly size: number; readonly isSelected: (rowIdx: number, id: number) => boolean }): JSX.Element {
  return (
    <div class="space-y-3">
      <For each={props.rows}>
        {(row, rowIdx) => (
          <div class="flex items-center gap-3">
            <For each={row}>
              {(id) => (
                <GameIcon
                  src={runeIconUrl(id)} label={runeName(id)} size={props.size} round title={runeName(id)}
                  class={props.isSelected(rowIdx(), id) ? "bg-base-300! ring-2 ring-base-content" : "opacity-25 grayscale"}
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
  const subRows = (): Rows => (RUNE_TREES[props.page.subStyleId] ?? []).slice(1);
  const subChosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(4, 6));
  return (
    <div class="mt-6 flex flex-wrap gap-x-12 gap-y-6">
      <div class="space-y-3">
        <h3 class="text-muted">{runeName(props.page.primaryStyleId)}</h3>
        <RuneRows rows={primaryRows().slice(0, 1)} size={40} isSelected={(_, id) => primaryChosen().has(id)} />
        <RuneRows rows={primaryRows().slice(1)} size={32} isSelected={(_, id) => primaryChosen().has(id)} />
      </div>
      <div class="space-y-3">
        <h3 class="text-muted">{runeName(props.page.subStyleId)}</h3>
        <RuneRows rows={subRows()} size={32} isSelected={(_, id) => subChosen().has(id)} />
      </div>
      <div class="space-y-3">
        <h3 class="text-muted">{t("Fragments")}</h3>
        <RuneRows rows={STAT_SHARD_ROWS} size={24} isSelected={(rowIdx, id) => props.page.statShardIds[rowIdx] === id} />
      </div>
    </div>
  );
}

const pageLabel = (entry: AdaptedRunePage): string =>
  entry.page.games > 0 ? `${runeName(entry.page.subStyleId)}, ${formatWinRate(entry.page.winRate)} WR` : runeName(entry.page.subStyleId);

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
            <div class="flex flex-wrap items-center gap-3">
              <h2 class="mr-auto text-lg font-semibold">{runeName(active().page.selectedPerkIds[0] ?? 0)}</h2>
              <Show when={props.runePages.length > 1}>
                <SegmentedControl
                  ariaLabel={t("Page de runes")} value={String(activeIdx())} onChange={(id) => { props.onSelect(Number(id)); }}
                  segments={props.runePages.map((entry, idx) => ({
                    id: String(idx), label: pageLabel(entry), iconUrl: runeIconUrl(entry.page.selectedPerkIds[0] ?? 0) ?? undefined,
                    hint: entry.page.matchupSpecific ? `${entry.page.name}, ${t("spécifique au matchup")}` : entry.page.name,
                  }))}
                />
              </Show>
            </div>
            <Show when={active().adaptations[0]}>{(text) => <p class="mt-1 max-w-[72ch] text-muted">{plainList(text())}</p>}</Show>
            <RuneTrees page={active().page} />
          </>
        )}
      </Show>
    </section>
  );
}
