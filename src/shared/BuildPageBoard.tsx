import { For, Show, type JSX } from "solid-js";

import { formatPercent } from "./format";
import { GameIcon } from "./GameIcon";
import { Icon } from "./Icon";
import { itemIconUrl } from "./icons";
import type { PageAlternative, PageSlot } from "./meta-types";
import type { BuildPage, InGameState, ResolvedItemRef } from "./types";

export interface BuildPageBoardProps {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly owned?: ReadonlySet<number>;
  readonly targetId?: number | null;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSelectItem?: (itemId: number) => void;
}

const COLUMN_HEADERS = ["Bottes", "1", "2", "3", "4", "5"] as const;

export function pageSlots(page: BuildPage): readonly (PageSlot | null)[] {
  return [page.boots, ...page.items];
}

export function activePage(pages: readonly BuildPage[], activeId: string | null): BuildPage | null {
  const wanted = new Set(activeId?.split("-"));
  const similar = (page: BuildPage): boolean => page.id.split("-").filter((part) => wanted.has(part)).length >= 2;
  return pages.find((page) => page.id === activeId) ?? pages.find((page) => similar(page)) ?? pages[0] ?? null;
}

const STACKED_SOURCES: ReadonlyMap<number, number> = new Map([[3040, 3003], [3042, 3004], [3121, 3119]]);

export function localOwnedIds(game: InGameState): ReadonlySet<number> {
  const items = game.players.find((player) => player.isLocalPlayer)?.items ?? [];
  return new Set(items.map((item) => STACKED_SOURCES.get(item.id) ?? item.id));
}

interface PageTabsProps {
  readonly pages: readonly BuildPage[];
  readonly active: BuildPage | null;
  readonly onSelectPage: (pageId: string) => void;
}

function PageTabs(props: PageTabsProps): JSX.Element {
  return (
    <div class="flex flex-wrap gap-1.5" role="tablist">
      <For each={props.pages}>
        {(page) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.active?.id === page.id}
            class="flex flex-col items-start rounded-sm px-2.5 py-1 text-left transition-colors"
            classList={{
              "bg-base-300 text-base-content ring-1 ring-frame": props.active?.id === page.id,
              "bg-base-100 text-base-content/70 ring-1 ring-line hover:text-base-content": props.active?.id !== page.id,
            }}
            onClick={() => { props.onSelectPage(page.id); }}
          >
            <span class="text-xs font-semibold uppercase">{page.name}</span>
            <span class="text-[11px] opacity-80 tabular-nums">
              {page.games > 0 ? `${formatPercent(page.winRate)} WR · ${formatPercent(page.pickRate)} joué` : "Preset local"}
            </span>
          </button>
        )}
      </For>
    </div>
  );
}

function Pickable(props: {
  readonly itemId: number;
  readonly title: string;
  readonly onSelect: ((itemId: number) => void) | undefined;
  readonly renderBody: () => JSX.Element;
}): JSX.Element {
  return (
    <Show
      when={props.onSelect}
      fallback={<div class="flex flex-col items-center gap-0.5" title={props.title}>{props.renderBody()}</div>}
    >
      {(select) => (
        <button
          type="button"
          class="flex flex-col items-center gap-0.5 rounded-sm hover:brightness-125"
          title={props.title}
          onClick={() => { select()(props.itemId); }}
        >
          {props.renderBody()}
        </button>
      )}
    </Show>
  );
}

function Alternative(props: {
  readonly alternative: PageAlternative;
  readonly targeted: boolean;
  readonly owned: boolean;
  readonly onSelect: ((itemId: number) => void) | undefined;
}): JSX.Element {
  const pendingRing = (): string => (props.targeted ? "ring-1 ring-primary" : "ring-1 ring-frame");
  const item = (): ResolvedItemRef => props.alternative.item;
  return (
    <Pickable itemId={item().id} title={`${item().name} — ${props.alternative.reason}`} onSelect={props.onSelect}
      renderBody={() => (
        <>
          <GameIcon
            src={itemIconUrl(item().id)}
            label={item().name}
            size={26}
            class={props.owned ? "ring-2 ring-success" : pendingRing()}
          />
          <span class="line-clamp-2 text-center text-[9px] leading-tight text-base-content/70">{props.alternative.reason}</span>
        </>
      )}
    />
  );
}

function SlotCost(props: { readonly item: ResolvedItemRef; readonly owned: boolean }): JSX.Element {
  return (
    <Show
      when={!props.owned}
      fallback={<span class="text-[11px] font-bold text-success" title="Possédé"><Icon name="check" size={12} /></span>}
    >
      <Show when={props.item.totalGold > 0}>
        <span class="text-[11px] font-semibold text-gold tabular-nums">{props.item.totalGold.toLocaleString("fr-FR")}</span>
      </Show>
    </Show>
  );
}

function slotRing(highlighted: boolean, owned: boolean): string {
  if (highlighted) {
    return "ring-2 ring-primary";
  }
  return owned ? "opacity-40 ring-1 ring-frame" : "ring-1 ring-frame";
}

function SlotColumn(props: {
  readonly header: string;
  readonly slot: PageSlot | null;
  readonly props: BuildPageBoardProps;
}): JSX.Element {
  const isOwned = (id: number): boolean => props.props.owned?.has(id) === true;
  const isFilled = (slot: PageSlot): boolean => isOwned(slot.item.id) || slot.alternatives.some((alt) => isOwned(alt.item.id));
  const isTarget = (id: number): boolean => props.props.targetId === id;
  return (
    <div class="flex min-w-0 flex-col items-center gap-1.5">
      <span class="scio-label max-w-full truncate text-[10px] tracking-normal!">{props.header}</span>
      <Show when={props.slot}>
        {(slot) => (
          <>
            <Pickable
              itemId={slot().item.id}
              title={slot().item.name}
              onSelect={props.props.onSelectItem}
              renderBody={() => (
                <>
                  <GameIcon
                    src={itemIconUrl(slot().item.id)}
                    label={slot().item.name}
                    size={40}
                    class={slotRing(isTarget(slot().item.id), isFilled(slot()))}
                  />
                  <SlotCost item={slot().item} owned={isOwned(slot().item.id)} />
                </>
              )}
            />
            <For each={slot().alternatives}>
              {(alternative) => (
                <Alternative
                  alternative={alternative}
                  targeted={isTarget(alternative.item.id)}
                  owned={isOwned(alternative.item.id)}
                  onSelect={props.props.onSelectItem}
                />
              )}
            </For>
          </>
        )}
      </Show>
    </div>
  );
}

export function BuildPageBoard(props: BuildPageBoardProps): JSX.Element {
  const active = (): BuildPage | null => activePage(props.pages, props.activeId);

  return (
    <div class="space-y-3">
      <PageTabs pages={props.pages} active={active()} onSelectPage={props.onSelectPage} />
      <Show when={active()}>
        {(page) => (
          <div class="grid items-start gap-x-1.5" style={{ "grid-template-columns": "minmax(0, 1.4fr) repeat(5, minmax(0, 1fr))" }}>
            <For each={pageSlots(page())}>
              {(slot, idx) => <SlotColumn header={COLUMN_HEADERS[idx()] ?? ""} slot={slot} props={props} />}
            </For>
          </div>
        )}
      </Show>
    </div>
  );
}
