import { For, Show, type JSX } from "solid-js";

import { activePage, formatGold, formatPercent, localOwnedIds, pageSlots } from "../shared/format";
import { ItemIcon } from "../shared/ItemIcon";
import { Icon } from "../shared/Icon";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { PageSlot } from "../shared/meta-types";
import type { BuildPage, InGameState, MatchDecision, PlannedItem, ResolvedItemRef } from "../shared/types";

interface Swap {
  readonly base: PlannedItem;
  readonly reason: string;
  readonly replaced: boolean;
}

interface BuildRow {
  readonly item: ResolvedItemRef;
  readonly owned: boolean;
  readonly swap: Swap | null;
}

interface PricedRow extends BuildRow {
  readonly goldNeeded: number;
}

function slotRow(slot: PageSlot, owned: ReadonlySet<number>): BuildRow {
  const ownedItem = [slot.item, ...slot.alternatives.map((alt) => alt.item)].find((item) => owned.has(item.id));
  return { item: ownedItem ?? slot.item, owned: ownedItem !== undefined, swap: null };
}

function withRecommendation(rows: readonly BuildRow[], decision: MatchDecision): readonly BuildRow[] {
  const { plannedItem, recommendedItems } = decision.itemization;
  const pending = rows.filter((row) => !row.owned);
  const base = plannedItem === null ? pending[0] : pending.find((row) => row.item.id === plannedItem.itemId);
  const rec = recommendedItems[0];
  if (base === undefined || rec === undefined || rec.itemId === base.item.id) {
    return rows;
  }
  const swap = { base: { itemId: base.item.id, name: base.item.name }, reason: rec.shortReason };
  const existing = pending.find((row) => row.item.id === rec.itemId);
  if (existing === undefined) {
    const replacement = { item: { id: rec.itemId, name: rec.name, totalGold: rec.totalGold }, owned: false, swap: { ...swap, replaced: true } };
    return rows.map((row) => (row === base ? replacement : row));
  }
  const advanced = { ...existing, swap: { ...swap, replaced: false } };
  return rows.flatMap((row) => {
    if (row === existing) {
      return [];
    }
    return row === base ? [advanced, row] : [row];
  });
}

function remainingCost(decision: MatchDecision, item: ResolvedItemRef): number {
  const { recommendedItems, bootsCandidates } = decision.itemization;
  return [...recommendedItems, ...bootsCandidates].find((rec) => rec.itemId === item.id)?.remainingCost ?? item.totalGold;
}

function buildRows(game: InGameState, decision: MatchDecision): readonly PricedRow[] {
  const page = activePage(decision.buildPages, decision.activePageId);
  if (page === null) {
    return [];
  }
  const owned = localOwnedIds(game);
  const rows = pageSlots(page).flatMap((slot) => (slot === null ? [] : [slotRow(slot, owned)]));
  let cumulative = 0;
  return withRecommendation(rows, decision).map((row) => {
    cumulative += row.owned ? 0 : remainingCost(decision, row.item);
    return { item: row.item, owned: row.owned, swap: row.swap, goldNeeded: cumulative };
  });
}

function goldPerMinute(game: InGameState): number | null {
  const minutes = game.gameTimeSec / 60;
  const equipped = game.players.find((player) => player.isLocalPlayer)?.equippedGold ?? 0;
  return minutes < 1 ? null : (equipped + game.currentGold) / minutes;
}

function eta(game: InGameState, goldNeeded: number): string {
  const missing = goldNeeded - game.currentGold;
  const rate = goldPerMinute(game);
  if (missing <= 0) {
    return "achetable";
  }
  return rate === null ? "" : `≈ ${String(Math.max(1, Math.round(missing / rate)))} min`;
}

function BannedIcon(props: { readonly item: PlannedItem }): JSX.Element {
  return (
    <span class="relative inline-flex shrink-0">
      <ItemIcon id={props.item.itemId} name={props.item.name} size={20} radius={4} class="opacity-60" />
      <svg viewBox="0 0 20 20" aria-hidden="true" class="absolute inset-0 size-full text-error">
        <circle cx="10" cy="10" r="8.5" fill="none" stroke="currentColor" stroke-width="2" />
        <path d="M4 16 16 4" stroke="currentColor" stroke-width="2" />
      </svg>
    </span>
  );
}

function SwapLine(props: { readonly swap: Swap }): JSX.Element {
  return (
    <span class="mt-1 flex items-start gap-2 text-xs leading-snug text-base-content/70">
      <Show when={props.swap.replaced}>
        <BannedIcon item={props.swap.base} />
      </Show>
      <span class="min-w-0">
        <span class="text-muted">{props.swap.replaced ? "Au lieu de" : "Avant"} {props.swap.base.name} : </span>
        {props.swap.reason}
      </span>
    </span>
  );
}

function OwnedRow(props: { readonly item: ResolvedItemRef }): JSX.Element {
  return (
    <div class="grid grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-3.5 py-1">
      <ItemIcon id={props.item.id} name={props.item.name} size={28} radius={6} class="ml-1.5 opacity-45 ring-1 ring-frame" />
      <span class="truncate text-[12.5px] text-muted">{props.item.name}</span>
      <span class="text-muted"><Icon name="check" size={12} /></span>
    </div>
  );
}

function PendingRow(props: {
  readonly row: PricedRow;
  readonly game: InGameState;
  readonly target: boolean;
  readonly onSelect: (itemId: number) => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="grid w-full grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-3.5 rounded-lg py-2 text-left hover:bg-panel"
      aria-pressed={props.target}
      onClick={() => { props.onSelect(props.row.item.id); }}
    >
      <ItemIcon
        focusable={false}
        id={props.row.item.id}
        name={props.row.item.name}
        size={40}
        radius={8}
        class={props.target ? "ring-2 ring-signal" : "ring-1 ring-frame"}
      />
      <span class="min-w-0">
        <span class="block truncate text-sm font-semibold">{props.row.item.name}</span>
        <Show when={props.row.swap}>{(swap) => <SwapLine swap={swap()} />}</Show>
      </span>
      <span class="self-start pt-0.5 text-right text-xs whitespace-nowrap text-muted tabular-nums">
        <span class="block text-[13px] text-gold">{formatGold(props.row.goldNeeded)}</span>
        {eta(props.game, props.row.goldNeeded)}
      </span>
    </button>
  );
}

export function BuildList(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision;
  readonly onSelectItem: (itemId: number) => void;
  readonly onSelectPage: (pageId: string) => void;
}): JSX.Element {
  const rows = (): readonly PricedRow[] => buildRows(props.game, props.decision);
  const targetId = (): number | null => props.decision.targetItemId ?? rows().find((row) => !row.owned)?.item.id ?? null;

  return (
    <div class="space-y-2">
      <Show when={props.decision.buildPages.length > 1}>
        <SegmentedControl
          ariaLabel="Page de build"
          segments={props.decision.buildPages.map((page: BuildPage) => ({
            id: page.id,
            label: page.games > 0 ? `${page.name} · ${formatPercent(page.winRate)}` : page.name,
            hint: page.games > 0 ? `${formatPercent(page.winRate)} WR · ${formatPercent(page.pickRate)} joué` : "Preset local",
          }))}
          value={activePage(props.decision.buildPages, props.decision.activePageId)?.id ?? ""}
          onChange={props.onSelectPage}
        />
      </Show>
      <div>
        <For each={rows()} fallback={<p class="py-2 text-sm text-muted">Aucune page de build pour ce champion.</p>}>
          {(row) => (
            <Show when={!row.owned} fallback={<OwnedRow item={row.item} />}>
              <PendingRow row={row} game={props.game} target={row.item.id === targetId()} onSelect={props.onSelectItem} />
            </Show>
          )}
        </For>
      </div>
    </div>
  );
}
