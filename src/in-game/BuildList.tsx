import { For, Show, type JSX } from "solid-js";

import { activePage, formatPercent, localOwnedIds, pageSlots, plainList } from "../shared/format";
import { Gold } from "../shared/Gold";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { BuildPage, InGameState, MatchDecision, PageSlot, PlannedItem, ResolvedItemRef } from "../shared/types";

interface Swap { readonly base: PlannedItem; readonly reason: string; readonly replaced: boolean }
interface BuildRow { readonly item: ResolvedItemRef; readonly owned: boolean; readonly swap: Swap | null }
interface PricedRow extends BuildRow { readonly goldNeeded: number }

function slotRow(slot: PageSlot, owned: ReadonlySet<number>): BuildRow {
  const ownedItem = [slot.item, ...slot.alternatives.map((alt) => alt.item)].find((item) => owned.has(item.id));
  return { item: ownedItem ?? slot.item, owned: ownedItem !== undefined, swap: null };
}

function withRecommendation(rows: readonly BuildRow[], decision: MatchDecision): readonly BuildRow[] {
  const { plannedItem, recommendedItems } = decision.itemization;
  const pending = rows.filter((row) => !row.owned);
  const base = plannedItem === null ? pending[0] : pending.find((row) => row.item.id === plannedItem.itemId);
  const rec = recommendedItems[0];
  if (base === undefined || rec === undefined || rec.itemId === base.item.id) { return rows; }
  const swap = { base: { itemId: base.item.id, name: base.item.name }, reason: rec.shortReason };
  const existing = pending.find((row) => row.item.id === rec.itemId);
  if (existing === undefined) {
    const replacement = { item: { id: rec.itemId, name: rec.name, totalGold: rec.totalGold }, owned: false, swap: { ...swap, replaced: true } };
    return rows.map((row) => (row === base ? replacement : row));
  }
  const advanced = { ...existing, swap: { ...swap, replaced: false } };
  return rows.flatMap((row) => {
    if (row === existing) { return []; }
    return row === base ? [advanced, row] : [row];
  });
}

function remainingCost(decision: MatchDecision, item: ResolvedItemRef): number {
  const { recommendedItems, bootsCandidates } = decision.itemization;
  return [...recommendedItems, ...bootsCandidates].find((rec) => rec.itemId === item.id)?.remainingCost ?? item.totalGold;
}

function buildRows(game: InGameState, decision: MatchDecision): readonly PricedRow[] {
  const page = activePage(decision.buildPages, decision.activePageId);
  if (page === null) { return []; }
  const owned = localOwnedIds(game);
  const rows = pageSlots(page).flatMap((slot) => (slot === null ? [] : [slotRow(slot, owned)]));
  let cumulative = 0;
  return withRecommendation(rows, decision).map((row) => {
    cumulative += row.owned ? 0 : remainingCost(decision, row.item);
    return { item: row.item, owned: row.owned, swap: row.swap, goldNeeded: cumulative };
  });
}

function eta(game: InGameState, goldNeeded: number): string {
  const missing = goldNeeded - game.currentGold;
  if (missing <= 0) { return "achetable"; }
  const minutes = game.gameTimeSec / 60;
  if (minutes < 1) { return ""; }
  const equipped = game.players.find((player) => player.isLocalPlayer)?.equippedGold ?? 0;
  return `≈ ${String(Math.max(1, Math.round(missing / ((equipped + game.currentGold) / minutes))))} min`;
}

function SwapLine(props: { readonly swap: Swap }): JSX.Element {
  return (
    <span class="mt-1 block text-xs text-muted">
      {props.swap.replaced ? t("Au lieu de") : t("Avant")} {props.swap.base.name} : {plainList(props.swap.reason)}
    </span>
  );
}

function PendingRow(props: { readonly row: PricedRow; readonly game: InGameState; readonly target: boolean; readonly onSelect: (itemId: number) => void }): JSX.Element {
  const size = (): number => (props.target ? 56 : 36);
  return (
    <button type="button" class="grid w-full grid-cols-[56px_minmax(0,1fr)_auto] items-center gap-4 rounded-sm py-1 text-left hover:bg-panel" aria-pressed={props.target} onClick={() => { props.onSelect(props.row.item.id); }}>
      <span class="grid place-items-center"><ItemIcon focusable={false} id={props.row.item.id} name={props.row.item.name} size={size()} radius={4} /></span>
      <span class="min-w-0">
        <span class="block truncate font-semibold">{props.row.item.name}</span>
        <Show when={props.row.swap}>{(swap) => <SwapLine swap={swap()} />}</Show>
      </span>
      <span class="pr-2 text-right whitespace-nowrap">
        <Show when={props.target}><Gold amount={props.row.goldNeeded} role="price" /></Show>
        <span class="block text-xs text-muted">{eta(props.game, props.row.goldNeeded)}</span>
      </span>
    </button>
  );
}

function OwnedRow(props: { readonly item: ResolvedItemRef }): JSX.Element {
  return (
    <div class="grid grid-cols-[56px_minmax(0,1fr)_auto] items-center gap-4 py-1 text-muted">
      <span class="grid place-items-center"><ItemIcon id={props.item.id} name={props.item.name} size={24} radius={4} class="opacity-50" /></span>
      <span class="truncate">{props.item.name}</span>
      <Icon name="check" size={16} class="mr-2" />
    </div>
  );
}

export function BuildList(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision;
  readonly onSelectItem: (itemId: number) => void;
  readonly onSelectPage: (pageId: string) => void;
}): JSX.Element {
  const rows = (): readonly PricedRow[] => buildRows(props.game, props.decision);
  const target = (): PricedRow | undefined => rows().find((row) => !row.owned && row.item.id === props.decision.targetItemId) ?? rows().find((row) => !row.owned);
  const title = (): string => {
    const next = target();
    if (next === undefined) { return rows().length === 0 ? t("Ton build") : t("Ton build est complet"); }
    return `${t("Prochain achat :")} ${next.item.name}`;
  };
  return (
    <section>
      <h2 class="text-lg font-semibold">{title()}</h2>
      <Show when={props.decision.buildPages.length > 1}>
        <div class="mt-4">
          <SegmentedControl
            ariaLabel={t("Page de build")}
            segments={props.decision.buildPages.map((page: BuildPage) => ({
              id: page.id,
              label: page.games > 0 ? `${plainList(page.name)}, ${formatPercent(page.winRate)} WR` : plainList(page.name),
              hint: page.games > 0 ? `${formatPercent(page.pickRate)} ${t("joué")}` : t("sans statistiques"),
            }))}
            value={activePage(props.decision.buildPages, props.decision.activePageId)?.id ?? ""}
            onChange={props.onSelectPage}
          />
        </div>
      </Show>
      <div class="mt-4 space-y-1">
        <For each={rows()} fallback={<p class="text-muted">{t("Aucune page de build pour ce champion.")}</p>}>
          {(row) => (
            <Show when={!row.owned} fallback={<OwnedRow item={row.item} />}>
              <PendingRow row={row} game={props.game} target={row.item.id === target()?.item.id} onSelect={props.onSelectItem} />
            </Show>
          )}
        </For>
      </div>
    </section>
  );
}
