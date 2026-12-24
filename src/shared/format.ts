import { t } from "./i18n";
import type { AppPhase, BuildPage, EloBracket, GameMode, InGameState, ModeLayout, OverlayConfig, OverlayWidget, PageSlot, PoolRoleKey } from "./types";

const PHASE_LABELS: Readonly<Record<AppPhase, string>> = {
  idle: "Veille", client: "Client LoL", champSelect: "Champ Select", inGame: "En partie",
};
const MODE_LABELS: Readonly<Record<GameMode, string>> = {
  rankedSolo: "Ranked Solo/Duo", rankedFlex: "Ranked Flex", normalDraft: "Draft Normale", aram: "ARAM", aramMayhem: "ARAM: Mayhem",
};
const WIDGET_LABELS: Readonly<Record<OverlayWidget, string>> = {
  goldDiff: "Or et menace", objectives: "Objectifs", items: "Achats", summoners: "Sorts ennemis", mayhem: "Équilibrage ARAM",
};
const ROLE_LABELS: Readonly<Record<PoolRoleKey, string>> = {
  top: "Top", jungle: "Jungle", mid: "Mid", bottom: "ADC", support: "Support",
};
const ELO_LABELS: Readonly<Record<EloBracket, string>> = {
  emeraldPlus: "Émeraude+", gold: "Or", allRanks: "Tous rangs",
};
const STACKED_SOURCES: ReadonlyMap<number, number> = new Map([[3040, 3003], [3042, 3004], [3121, 3119]]);
const PERCENT_SIGN = "\u202F%";

export function formatGameTime(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, "0")}:${String(safe % 60).padStart(2, "0")}`;
}

export function formatMinuteSecond(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  return `${String(Math.floor(safe / 60))}:${String(safe % 60).padStart(2, "0")}`;
}

export function formatMatchDate(epochMs: number): string {
  return new Date(epochMs).toLocaleString("fr-FR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).replace(",", "");
}

export function formatCooldown(seconds: number): string {
  const safe = Math.max(0, Math.ceil(seconds));
  return safe >= 60 ? `${String(Math.floor(safe / 60))}:${String(safe % 60).padStart(2, "0")}` : `${String(safe)}s`;
}

export function formatGold(amount: number): string {
  return `${amount.toLocaleString("fr-FR")}g`;
}

export function formatGoldCompact(amount: number): string {
  const abs = Math.abs(amount);
  return abs >= 1000 ? `${(abs / 1000).toFixed(1).replace(".", ",")}k` : String(abs);
}

export function formatGoldShort(diff: number): string {
  return diff === 0 ? formatGoldCompact(diff) : `${diff > 0 ? "+" : "−"}${formatGoldCompact(diff)}`;
}

export function formatGoldSigned(diff: number): string {
  const amount = `${Math.abs(diff).toLocaleString("fr-FR")} ${t("or")}`;
  return diff === 0 ? amount : `${diff > 0 ? "+" : "−"}${amount}`;
}

export function goldDiffTone(diff: number): string {
  if (diff === 0) {
    return "text-base-content";
  }
  return diff > 0 ? "text-success" : "text-error";
}

export function formatPercent(ratio: number): string {
  return `${String(Math.round(ratio * 100))}${PERCENT_SIGN}`;
}

function formatDecimalPercent(ratio: number): string {
  return `${(ratio * 100).toFixed(1).replace(".", ",")}${PERCENT_SIGN}`;
}

export function formatWinRate(ratio: number): string {
  return formatDecimalPercent(ratio);
}

export function formatPickRate(ratio: number): string {
  return ratio > 0 && ratio < 0.001 ? `< 0,1${PERCENT_SIGN}` : formatDecimalPercent(ratio);
}

export function formatEloLabel(elo: EloBracket): string {
  return t(ELO_LABELS[elo]);
}

export function formatGamesCount(games: number): string {
  const safe = Math.max(0, Math.floor(games));
  return safe >= 1000 ? `${(safe / 1000).toFixed(1).replace(".", ",")}k parties` : `${String(safe)} ${safe <= 1 ? "partie" : "parties"}`;
}

export function formatGamesExact(games: number): string {
  const safe = Math.max(0, Math.floor(games));
  return `${safe.toLocaleString("fr-FR")} ${safe <= 1 ? "partie" : "parties"}`;
}

export function isLowSample(games: number): boolean {
  return games > 0 && games < 100;
}

export function formatPhaseLabel(phase: AppPhase): string {
  return t(PHASE_LABELS[phase]);
}

export function formatModeLabel(mode: GameMode | null): string {
  return mode === null ? t("Aucun mode") : t(MODE_LABELS[mode]);
}

export function formatWidgetLabel(widget: OverlayWidget): string {
  return t(WIDGET_LABELS[widget]);
}

export function formatRoleLabel(role: PoolRoleKey): string {
  return ROLE_LABELS[role];
}

export function formatModifierPercent(multiplier: number): string {
  const delta = Math.round((multiplier - 1) * 100);
  return delta === 0 ? `0${PERCENT_SIGN}` : `${delta > 0 ? "+" : "−"}${String(Math.abs(delta))}${PERCENT_SIGN}`;
}

export function plainList(text: string): string {
  return text.replaceAll(/ [·•] /gu, ", ");
}

export function formatWinRatio(wins: number, games: number): string {
  return games > 0 ? formatPercent(wins / games) : `–${PERCENT_SIGN}`;
}

export function pageSlots(page: BuildPage): readonly (PageSlot | null)[] {
  return [page.boots, ...page.items];
}

export function matchedPage(pages: readonly BuildPage[], pageId: string | null): BuildPage | null {
  const wanted = new Set(pageId?.split("-"));
  const similar = (page: BuildPage): boolean => page.id.split("-").filter((part) => wanted.has(part)).length >= 2;
  return pages.find((page) => page.id === pageId) ?? pages.find((page) => similar(page)) ?? null;
}

export function activePage(pages: readonly BuildPage[], activeId: string | null): BuildPage | null {
  return matchedPage(pages, activeId) ?? pages[0] ?? null;
}

export function localOwnedIds(game: InGameState): ReadonlySet<number> {
  const items = game.players.find((player) => player.isLocalPlayer)?.items ?? [];
  return new Set(items.map((item) => STACKED_SOURCES.get(item.id) ?? item.id));
}

export function isAramGame(game: InGameState | null): boolean {
  return game !== null && game.aramModifiers !== null;
}

export function configForMode(config: OverlayConfig, aram: boolean): OverlayConfig {
  return aram ? { ...config, ...config.aram } : config;
}

export function mergeModeConfig(config: OverlayConfig, aram: boolean, next: OverlayConfig): OverlayConfig {
  const layout: ModeLayout = { enabledWidgets: next.enabledWidgets, widgets: next.widgets };
  return aram
    ? { ...next, enabledWidgets: config.enabledWidgets, widgets: config.widgets, aram: layout }
    : { ...next, aram: config.aram };
}

export function withModeLayout(config: OverlayConfig, aram: boolean, layout: ModeLayout): OverlayConfig {
  return mergeModeConfig(config, aram, { ...configForMode(config, aram), ...layout });
}

export function withGlobalOpacity(config: OverlayConfig, opacity: number): OverlayConfig {
  const apply = (layout: ModeLayout): ModeLayout => ({
    ...layout,
    widgets: {
      goldDiff: { ...layout.widgets.goldDiff, opacity },
      objectives: { ...layout.widgets.objectives, opacity },
      items: { ...layout.widgets.items, opacity },
      summoners: { ...layout.widgets.summoners, opacity },
      mayhem: { ...layout.widgets.mayhem, opacity },
    },
  });
  return { ...config, ...apply(config), opacity, aram: apply(config.aram) };
}
