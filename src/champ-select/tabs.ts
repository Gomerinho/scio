import { t } from "../shared/i18n";
import type { Segment } from "../shared/SegmentedControl";
import type { ChampSelectBundle, DraftCoach, GameMode } from "../shared/types";

export type ChampSelectTab = "build" | "draft" | "bench" | "augments";

export function isAramMode(gameMode: GameMode | null): boolean {
  return gameMode === "aram" || gameMode === "aramMayhem";
}

export function champSelectSegments(
  gameMode: GameMode | null,
  bundle: ChampSelectBundle,
  coach: DraftCoach | null,
): readonly Segment<ChampSelectTab>[] {
  const build: Segment<ChampSelectTab> = { id: "build", label: t("Build & runes") };
  if (!isAramMode(gameMode)) {
    return [build, { id: "draft", label: t("Draft"), count: bundle.counters.length, hint: `${String(bundle.counters.length)} ${t("counters méta de ton vis-à-vis")}` }];
  }
  const bench: Segment<ChampSelectTab> = { id: "bench", label: t("Banc ARAM"), count: coach?.bench.length ?? 0 };
  const augments = bundle.meta.augmentSynergies.length > 0 && gameMode === "aramMayhem";
  return augments ? [build, bench, { id: "augments", label: t("Augments") }] : [build, bench];
}

export function visibleTab(segments: readonly Segment<ChampSelectTab>[], wanted: ChampSelectTab): ChampSelectTab {
  return segments.some((segment) => segment.id === wanted) ? wanted : "build";
}
