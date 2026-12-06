import { t } from "./i18n";
import type { AppPhase, EloBracket, GameMode, OverlayWidget, PoolRoleKey } from "./types";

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

const PERCENT_SIGN = "\u202F%";

export function formatGameTime(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, "0")}:${String(safe % 60).padStart(2, "0")}`;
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
  if (diff === 0) {
    return formatGoldCompact(diff);
  }
  return `${diff > 0 ? "+" : "−"}${formatGoldCompact(diff)}`;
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

export function formatWinRatio(wins: number, games: number): string {
  return games > 0 ? formatPercent(wins / games) : `–${PERCENT_SIGN}`;
}
