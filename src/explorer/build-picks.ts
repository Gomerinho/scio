import { matchedPage } from "../shared/format";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import type { BuildPage, BuildPick, ExploreResult } from "../shared/types";

interface KeptBuild { readonly page: BuildPage; readonly note: string }

const isAram = (result: ExploreResult): boolean => result.role === "aram" || result.role === "aramMayhem";

function findPick(picks: readonly BuildPick[], result: ExploreResult, opponentId: number | null): BuildPick | undefined {
  return picks.find((pick) => pick.championId === result.championId && pick.aram === isAram(result) && pick.opponentId === opponentId);
}

export function keptBuild(picks: readonly BuildPick[], result: ExploreResult): KeptBuild | null {
  const pick = findPick(picks, result, result.opponentId) ?? findPick(picks, result, null);
  const page = matchedPage(result.buildPages, pick?.pageId ?? null);
  if (pick === undefined || page === null) { return null; }
  if (page.id !== pick.pageId) { return { page, note: t("Proche de ton choix") }; }
  return { page, note: pick.opponentId === null ? t("Gardé en sélection") : `${t("Gardé contre")} ${result.opponent ?? ""}` };
}

export function keepBuild(store: ScioStore, result: ExploreResult, pageId: string): void {
  const config = store.config();
  const replaced = findPick(config.buildPicks, result, result.opponentId);
  const others = config.buildPicks.filter((pick) => pick !== replaced);
  const byDefault = keptBuild(others, result)?.page ?? result.buildPages[0];
  const own: BuildPick = { championId: result.championId, opponentId: result.opponentId, aram: isAram(result), pageId };
  void store.updateConfig({ ...config, buildPicks: byDefault?.id === pageId ? others : [...others, own] });
}
