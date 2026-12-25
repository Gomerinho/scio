import { formatWinRate } from "./format";
import { t } from "./i18n";
import { runeIconUrl, runeName } from "./runes";
import type { Segment } from "./SegmentedControl";
import type { AdaptedRunePage } from "./types";

function traits({ page }: AdaptedRunePage): readonly number[] {
  const [keystone = 0, ...rest] = page.selectedPerkIds;
  return [keystone, page.subStyleId, ...rest, ...page.statShardIds];
}

function distinctRune(pages: readonly AdaptedRunePage[], entry: AdaptedRunePage): number {
  const rivals = pages.filter((other) => other !== entry).map((other) => traits(other));
  const sharedBy = (id: number): number => rivals.filter((ids) => ids.includes(id)).length;
  return traits(entry).reduce((best, id) => (sharedBy(id) < sharedBy(best) ? id : best));
}

export function runeSegments(pages: readonly AdaptedRunePage[]): readonly Segment<string>[] {
  return pages.map((entry, idx) => {
    const id = distinctRune(pages, entry);
    const { games, matchupSpecific, name, winRate } = entry.page;
    return { id: String(idx), label: games > 0 ? `${runeName(id)}, ${formatWinRate(winRate)} WR` : runeName(id), hint: matchupSpecific ? `${name}, ${t("spécifique au matchup")}` : name, iconUrl: runeIconUrl(id) ?? undefined };
  });
}
