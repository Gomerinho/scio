import { activePage, localOwnedIds, pageSlots } from "../shared/format";
import { t } from "../shared/i18n";
import type { InGameState, MatchDecision, PageSlot, PlannedItem, ResolvedItemRef } from "../shared/types";

export interface Swap { readonly base: PlannedItem; readonly reason: string; readonly replaced: boolean }
interface BuildRow { readonly item: ResolvedItemRef; readonly owned: boolean; readonly swap: Swap | null }
export interface PricedRow extends BuildRow { readonly isTarget: boolean; readonly goldNeeded: number }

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

export function buildRows(game: InGameState, decision: MatchDecision): readonly PricedRow[] {
  const page = activePage(decision.buildPages, decision.activePageId);
  if (page === null) { return []; }
  const owned = localOwnedIds(game);
  const rows = withRecommendation(pageSlots(page).flatMap((slot) => (slot === null ? [] : [slotRow(slot, owned)])), decision);
  const pending = rows.filter((row) => !row.owned);
  const target = pending.find((row) => row.item.id === decision.targetItemId) ?? pending[0];
  let cumulative = target === undefined ? 0 : remainingCost(decision, target.item);
  return rows.map((row) => {
    const { item, owned: bought, swap } = row;
    const isTarget = row === target;
    const cost = remainingCost(decision, item);
    if (!bought && !isTarget) { cumulative += cost; }
    return { item, owned: bought, swap, isTarget, goldNeeded: isTarget ? cost : cumulative };
  });
}

export function eta(game: InGameState, goldNeeded: number): string {
  const missing = goldNeeded - game.currentGold;
  if (missing <= 0) { return t("achetable"); }
  const minutes = game.gameTimeSec / 60;
  if (minutes < 1) { return ""; }
  const equipped = game.players.find((player) => player.isLocalPlayer)?.equippedGold ?? 0;
  return `≈ ${String(Math.max(1, Math.round(missing / ((equipped + game.currentGold) / minutes))))} min`;
}
