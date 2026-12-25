import { For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { WinRate } from "../shared/memory-types";
import { tipOn } from "../shared/tip";

const ENOUGH_GAMES = 20;
export const FIRST_PERCENT_GAMES = 5;

export const winsOf = (rows: readonly WinRate[]): number => rows.reduce((total, row) => total + row.wins, 0);
export const gamesOf = (rows: readonly WinRate[]): number => rows.reduce((total, row) => total + row.games, 0);
export const rate = (row: WinRate): string => formatPercent(row.wins / row.games);
export const count = (value: number, word: string): string => `${String(value)} ${t(value > 1 ? `${word}s` : word)}`;

const AXIS: readonly (readonly [string, string])[] = [["left-1/4 -translate-x-1/2 @max-[640px]:hidden", "25"], ["left-1/2 -translate-x-1/2 text-base-content", "50 % de victoires"], ["left-3/4 -translate-x-1/2 @max-[640px]:hidden", "75"]];
const ROW_GRID = "grid grid-cols-[136px_minmax(0,1fr)_64px_72px] items-center gap-x-4";

function RateRow(props: { readonly row: WinRate; readonly sure: boolean }): JSX.Element {
  const pct = (): number => (props.row.wins / props.row.games) * 100;
  const tip = tipOn(() => (
    <>
      <b class="font-semibold">{props.row.champion}</b>
      <span class="block">{count(props.row.wins, "victoire")} {t("sur")} {formatGamesCount(props.row.games)}</span>
      <span class="block text-base-content/70">{t("Taux réel probable entre")} {props.row.lowPct} {t("et")} {props.row.highPct} %</span>
    </>
  ));
  return (
    <li class={`group -mx-2 h-11 rounded-sm px-2 ${ROW_GRID}`} classList={{ "text-muted": !props.sure }} {...tip}>
      <span class="flex min-w-0 items-center gap-3 font-medium">
        <GameIcon src={championIconUrl(props.row.champion)} label={props.row.champion} title="" size={28} round />
        <span class="truncate">{props.row.champion}</span>
      </span>
      <span class="relative h-full">
        <span
          class="absolute top-3.5 h-4" classList={{ "bg-info": pct() >= 50, "bg-error": pct() < 50, "opacity-40": !props.sure }}
          style={{ left: `${String(Math.min(50, pct()))}%`, width: `${String(Math.abs(pct() - 50))}%` }}
        />
        <span class="absolute inset-y-0 left-1/2 w-px bg-base-content/40" />
        <span
          class="absolute top-[21px] h-0.5 bg-base-content opacity-0 group-hover:opacity-90"
          style={{ left: `${String(props.row.lowPct)}%`, width: `${String(props.row.highPct - props.row.lowPct)}%` }}
        />
      </span>
      <span class="text-right whitespace-nowrap"><b class="font-semibold">{rate(props.row)}</b> WR</span>
      <span class="text-right whitespace-nowrap text-muted">{formatGamesCount(props.row.games)}</span>
    </li>
  );
}

export function RateChart(props: { readonly rows: readonly WinRate[] }): JSX.Element {
  const sure = (): readonly WinRate[] => props.rows.filter((row) => row.games >= ENOUGH_GAMES);
  const unsure = (): readonly WinRate[] => props.rows.filter((row) => row.games < ENOUGH_GAMES);
  return (
    <div class="mt-6">
      <div class={`mb-1 h-5 text-xs text-muted ${ROW_GRID}`} aria-hidden="true">
        <span />
        <span class="relative h-full whitespace-nowrap">
          <span class="absolute left-0">0 %</span>
          <For each={AXIS}>{([place, text]) => <span class={`absolute ${place}`}>{t(text)}</span>}</For>
          <span class="absolute right-0">100 %</span>
        </span>
      </div>
      <ul><For each={sure()}>{(row) => <RateRow row={row} sure />}</For></ul>
      <Show when={unsure().length > 0}>
        <p class="mt-6 mb-2 text-xs text-muted">{t("Moins de 20 parties")}</p>
        <ul><For each={unsure()}>{(row) => <RateRow row={row} sure={false} />}</For></ul>
      </Show>
    </div>
  );
}

export function RateList(props: { readonly rows: readonly WinRate[] }): JSX.Element {
  return (
    <ul class="mt-6 grid gap-x-12 gap-y-1 @xl:grid-cols-2">
      <For each={props.rows}>
        {(row) => (
          <li class="flex h-11 items-center gap-3">
            <GameIcon src={championIconUrl(row.champion)} label={row.champion} size={28} round />
            <span class="min-w-0 flex-1 truncate font-medium">{row.champion}</span>
            <span><b class="font-semibold">{rate(row)}</b> WR</span>
            <span class="w-20 text-right text-muted">{formatGamesCount(row.games)}</span>
          </li>
        )}
      </For>
    </ul>
  );
}
