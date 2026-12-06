import { formatPercent } from "./format";
import type { Segment } from "./SegmentedControl";
import type { PageSlot } from "./meta-types";
import type { BuildPage, InGameState } from "./types";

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

export function pageSegment(page: BuildPage): Segment<string> {
  return {
    id: page.id,
    label: page.games > 0 ? `${page.name} · ${formatPercent(page.winRate)}` : page.name,
    hint: page.games > 0 ? `${formatPercent(page.winRate)} WR · ${formatPercent(page.pickRate)} joué` : "Preset local",
  };
}
