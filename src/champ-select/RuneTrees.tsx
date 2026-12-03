import { For, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { RUNE_TREES, STAT_SHARD_ROWS } from "../shared/rune-trees";
import { runeIconUrl, runeName } from "../shared/runes";
import type { RunePageRecommendation } from "../shared/types";

type Rows = readonly (readonly number[])[];

const ROW_FIT_PX = 120;

function RuneNode(props: { readonly id: number; readonly size: number; readonly selected: boolean }): JSX.Element {
  return (
    <GameIcon
      src={runeIconUrl(props.id)}
      label={runeName(props.id)}
      size={props.size}
      round
      title={runeName(props.id)}
      class={props.selected ? "bg-base-100! ring-[1.5px] ring-base-content/75" : "opacity-[0.22] grayscale"}
    />
  );
}

function RuneRows(props: {
  readonly rows: Rows;
  readonly size: number;
  readonly isSelected: (rowIdx: number, id: number) => boolean;
  readonly justify?: "between" | "start";
}): JSX.Element {
  return (
    <For each={props.rows}>
      {(row, rowIdx) => (
        <div
          class="flex items-center"
          classList={{ "justify-between": props.justify !== "start", "justify-start gap-3.5": props.justify === "start" }}
        >
          <For each={row}>
            {(id) => (
              <RuneNode
                id={id}
                size={Math.min(props.size, Math.floor(ROW_FIT_PX / row.length))}
                selected={props.isSelected(rowIdx(), id)}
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

function PrimaryTree(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const rows = (): Rows => RUNE_TREES[props.page.primaryStyleId] ?? [];
  const chosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(0, 4));
  return (
    <div class="flex flex-col gap-2">
      <StyleHeader styleId={props.page.primaryStyleId} />
      <RuneRows rows={rows().slice(0, 1)} size={40} isSelected={(_, id) => chosen().has(id)} />
      <RuneRows rows={rows().slice(1)} size={28} isSelected={(_, id) => chosen().has(id)} />
    </div>
  );
}

function SecondaryTree(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const rows = (): Rows => (RUNE_TREES[props.page.subStyleId] ?? []).slice(1);
  const chosen = (): ReadonlySet<number> => new Set(props.page.selectedPerkIds.slice(4, 6));
  return (
    <div class="flex flex-col gap-2">
      <StyleHeader styleId={props.page.subStyleId} />
      <RuneRows rows={rows()} size={25} isSelected={(_, id) => chosen().has(id)} />
      <div class="mt-0.5 flex flex-col gap-1.5 border-t border-line pt-2">
        <RuneRows
          rows={STAT_SHARD_ROWS}
          size={18}
          justify="start"
          isSelected={(rowIdx, id) => props.page.statShardIds[rowIdx] === id}
        />
      </div>
    </div>
  );
}

export function RuneTrees(props: { readonly page: RunePageRecommendation }): JSX.Element {
  return (
    <div class="grid grid-cols-2 gap-3 px-4 pt-3 lg:gap-[18px]">
      <PrimaryTree page={props.page} />
      <SecondaryTree page={props.page} />
    </div>
  );
}
