import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { runeEffect, runeIconUrl, runeName } from "../shared/runes";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { AdaptedRunePage } from "../shared/types";

const SHOWN_PAGES = 2;

const isAdapted = (id: number, adaptations: readonly string[]): boolean =>
  adaptations.some((line) => line.toLowerCase().startsWith(runeName(id).toLowerCase()));

function RuneRow(props: { readonly id: number; readonly adaptations: readonly string[]; readonly opponent: string | null }): JSX.Element {
  const adapted = (): boolean => props.opponent !== null && isAdapted(props.id, props.adaptations);
  return (
    <div class="flex items-center gap-3">
      <GameIcon src={runeIconUrl(props.id)} label={runeName(props.id)} size={24} round class="bg-transparent!" />
      <div class="min-w-0">
        <p class="truncate">{runeName(props.id)}</p>
        <p class="truncate text-xs text-muted" title={runeEffect(props.id) ?? ""}>
          <Show when={adapted()} fallback={runeEffect(props.id)}><span class="text-base-content">{t("Choisie contre")} {props.opponent}</span></Show>
        </p>
      </div>
    </div>
  );
}

function Tree(props: { readonly entry: AdaptedRunePage; readonly styleId: number; readonly from: number; readonly to: number; readonly opponent: string | null }): JSX.Element {
  return (
    <div class="min-w-0 space-y-3">
      <h3 class="text-muted">{runeName(props.styleId)}</h3>
      <For each={props.entry.page.selectedPerkIds.slice(props.from, props.to)}>
        {(id) => <RuneRow id={id} adaptations={props.entry.adaptations} opponent={props.opponent} />}
      </For>
    </div>
  );
}

const pageLabel = (entry: AdaptedRunePage): string => `${runeName(entry.page.subStyleId)}, ${formatWinRate(entry.page.winRate)} WR`;

export function RunesWide(props: {
  readonly pages: readonly AdaptedRunePage[];
  readonly selected: number;
  readonly opponent: string | null;
  readonly onSelect: (idx: number) => void;
}): JSX.Element {
  const active = (): AdaptedRunePage | null => props.pages[props.selected] ?? props.pages[0] ?? null;
  return (
    <Show when={active()}>
      {(entry) => {
        const keystone = (): number => entry().page.selectedPerkIds[0] ?? 0;
        return (
          <section class="@container">
            <div class="flex flex-wrap items-center gap-4">
              <GameIcon src={runeIconUrl(keystone())} label={runeName(keystone())} size={48} round class="bg-transparent!" />
              <div class="min-w-0">
                <h2 class="text-lg font-semibold">{runeName(keystone())}</h2>
                <p class="text-muted">{runeEffect(keystone()) ?? t("Rune principale")}</p>
              </div>
              <Show when={props.pages.length > 1} fallback={<p class="ml-auto text-muted">{formatWinRate(entry().page.winRate)} WR</p>}>
                <div class="ml-auto">
                  <SegmentedControl
                    ariaLabel={t("Page de runes")} value={String(props.selected)} onChange={(id) => { props.onSelect(Number(id)); }}
                    segments={props.pages.slice(0, SHOWN_PAGES).map((item, idx) => ({ id: String(idx), label: pageLabel(item), hint: item.page.name, iconUrl: runeIconUrl(item.page.selectedPerkIds[0] ?? 0) ?? undefined }))}
                  />
                </div>
              </Show>
            </div>
            <div class="mt-6 grid grid-cols-2 gap-6">
              <Tree entry={entry()} styleId={entry().page.primaryStyleId} from={1} to={4} opponent={props.opponent} />
              <Tree entry={entry()} styleId={entry().page.subStyleId} from={4} to={6} opponent={props.opponent} />
            </div>
          </section>
        );
      }}
    </Show>
  );
}
