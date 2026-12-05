import { For, Index, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import type { AdaptedRunePage } from "../shared/draft-types";
import { runeEffect, runeIconUrl, runeName } from "../shared/runes";
import type { SkillKey } from "../shared/types";

const SKILL_KEYS: readonly SkillKey[] = ["Q", "W", "E", "R"];
const MAX_LEVEL = 18;
const SHOWN_PAGES = 2;

function isAdapted(id: number, adaptations: readonly string[]): boolean {
  const name = runeName(id).toLowerCase();
  return adaptations.some((line) => line.toLowerCase().startsWith(name));
}

function RuneRow(props: { readonly id: number; readonly adaptations: readonly string[]; readonly opponent: string | null }): JSX.Element {
  const adapted = (): boolean => props.opponent !== null && isAdapted(props.id, props.adaptations);
  const effect = (): string | null => runeEffect(props.id);
  const detail = (): string => {
    const name = effect() === null ? "" : runeName(props.id);
    return adapted() ? [name, `${t("contre")} ${props.opponent ?? ""}`].filter((part) => part !== "").join(" · ") : name;
  };
  return (
    <div class="grid grid-cols-[22px_minmax(0,1fr)] items-center gap-x-2.5 py-[3px]">
      <GameIcon src={runeIconUrl(props.id)} label={runeName(props.id)} size={22} round class="bg-transparent!" />
      <div class="min-w-0 text-[12.5px] leading-tight font-medium">
        <p class="truncate" title={effect() ?? runeName(props.id)}>{effect() ?? runeName(props.id)}</p>
        <Show when={detail() !== ""}>
          <p class="truncate text-[11px]" classList={{ "font-semibold text-base-content": adapted(), "font-normal text-muted": !adapted() }}>{detail()}</p>
        </Show>
      </div>
    </div>
  );
}

function TreeHeader(props: { readonly styleId: number }): JSX.Element {
  return (
    <div class="mb-1.5 flex items-center gap-[7px]">
      <GameIcon src={runeIconUrl(props.styleId)} label={runeName(props.styleId)} size={14} round class="bg-transparent!" />
      <span class="scio-label">{runeName(props.styleId)}</span>
    </div>
  );
}

function PageSwitch(props: { readonly pages: readonly AdaptedRunePage[]; readonly selected: number; readonly onSelect: (idx: number) => void }): JSX.Element {
  return (
    <div role="tablist" aria-label={t("Page de runes")} class="inline-flex shrink-0 gap-0.5 rounded-full border border-line bg-panel p-[3px]">
      <For each={props.pages}>
        {(entry, idx) => (
          <button
            type="button"
            role="tab"
            aria-selected={idx() === props.selected}
            aria-label={entry.page.name}
            title={entry.page.name}
            class="inline-flex h-[26px] items-center gap-1.5 rounded-full px-[11px] max-[999px]:px-2"
            classList={{
              "bg-base-300 ring-1 ring-frame ring-inset": idx() === props.selected,
              "hover:bg-base-200": idx() !== props.selected,
            }}
            onClick={() => { props.onSelect(idx()); }}
          >
            <GameIcon src={runeIconUrl(entry.page.selectedPerkIds[0] ?? 0)} label={entry.page.name} size={16} round class="bg-transparent!" />
            <small class="text-xs font-medium text-muted tabular-nums">{formatWinRate(entry.page.winRate)}</small>
          </button>
        )}
      </For>
    </div>
  );
}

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
        const perks = (): readonly number[] => entry().page.selectedPerkIds;
        const keystone = (): number => perks()[0] ?? 0;
        return (
          <div class="grid grid-cols-2 gap-x-3.5 gap-y-3 min-[1000px]:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)_minmax(0,1fr)] min-[1000px]:gap-x-[22px]">
            <div class="col-span-2 min-w-0 min-[1000px]:col-span-1">
              <div class="mb-1 flex min-h-8 items-center gap-2.5">
                <span class="scio-label">{t("Runes")}</span>
                <Show when={props.pages.length > 1} fallback={<span class="text-xs text-muted tabular-nums">{formatWinRate(entry().page.winRate)}</span>}>
                  <PageSwitch pages={props.pages.slice(0, SHOWN_PAGES)} selected={props.selected} onSelect={props.onSelect} />
                </Show>
              </div>
              <div class="mt-1 flex items-start gap-2.5">
                <GameIcon src={runeIconUrl(keystone())} label={runeName(keystone())} size={44} round class="bg-transparent!" />
                <div class="min-w-0">
                  <b class="block font-display text-sm font-bold">{runeName(keystone())}</b>
                  <span class="text-xs text-base-content/70">{runeEffect(keystone()) ?? ""}</span>
                </div>
              </div>
            </div>
            <div class="min-w-0 min-[1000px]:border-l min-[1000px]:border-line min-[1000px]:pl-[22px]">
              <TreeHeader styleId={entry().page.primaryStyleId} />
              <For each={perks().slice(1, 4)}>{(id) => <RuneRow id={id} adaptations={entry().adaptations} opponent={props.opponent} />}</For>
            </div>
            <div class="min-w-0 border-l border-line pl-3.5 min-[1000px]:pl-[22px]">
              <TreeHeader styleId={entry().page.subStyleId} />
              <For each={perks().slice(4, 6)}>{(id) => <RuneRow id={id} adaptations={entry().adaptations} opponent={props.opponent} />}</For>
            </div>
          </div>
        );
      }}
    </Show>
  );
}

export function SkillOrderGrid(props: { readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <Show when={props.order.length > 0}>
      <div class="mt-4 border-t border-line pt-3.5">
        <div class="flex items-center gap-2.5">
          <span class="scio-label">{t("Ordre des sorts")}</span>
          <span class="text-xs text-muted">{t("niveaux 1 à 18")}</span>
        </div>
        <div class="mt-2 grid grid-cols-[22px_repeat(18,minmax(0,1fr))] gap-[3px]">
          <For each={SKILL_KEYS}>
            {(key) => (
              <>
                <b class="text-center font-display text-xs leading-5 font-bold">{key}</b>
                <Index each={Array.from({ length: MAX_LEVEL }, (_, level) => props.order[level] === key)}>
                  {(on, level) => (
                    <i
                      class="h-[18px] rounded-[4px] text-center text-[10.5px] leading-[18px] font-semibold not-italic tabular-nums"
                      classList={{ "bg-base-300 text-base-content ring-1 ring-frame ring-inset": on(), "bg-panel text-transparent": !on() }}
                    >
                      {level + 1}
                    </i>
                  )}
                </Index>
              </>
            )}
          </For>
        </div>
      </div>
    </Show>
  );
}
