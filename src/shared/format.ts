import { t } from "./i18n";
import type { AppPhase, EloBracket, GameMode, OverlayWidget, PoolRoleKey } from "./types";

const PHASE_LABELS: Readonly<Record<AppPhase, string>> = {
  idle: "Veille",
  client: "Client LoL",
  champSelect: "Champ Select",
  inGame: "En partie",
};

const MODE_LABELS: Readonly<Record<GameMode, string>> = {
  rankedSolo: "Ranked Solo/Duo",
  rankedFlex: "Ranked Flex",
  normalDraft: "Draft Normale",
  aram: "ARAM",
  aramMayhem: "ARAM: Mayhem",
};

const WIDGET_LABELS: Readonly<Record<OverlayWidget, string>> = {
  goldDiff: "Or et menace",
  objectives: "Objectifs",
  items: "Achats",
  summoners: "Sorts ennemis",
  mayhem: "Équilibrage ARAM",
};

const ROLE_LABELS: Readonly<Record<PoolRoleKey, string>> = {
  top: "Top",
  jungle: "Jungle",
  mid: "Mid",
  bottom: "ADC",
  support: "Support",
};

export function formatGameTime(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const minutes = Math.floor(safe / 60);
  const seconds = safe % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function formatMatchDate(epochMs: number): string {
  return new Date(epochMs)
    .toLocaleString("fr-FR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })
    .replace(",", "");
}

export function formatCooldown(seconds: number): string {
  const safe = Math.max(0, Math.ceil(seconds));
  if (safe >= 60) {
    const mins = Math.floor(safe / 60);
    const rem = safe % 60;
    return `${String(mins)}:${String(rem).padStart(2, "0")}`;
  }
  return `${String(safe)}s`;
}

export function formatGold(amount: number): string {
  return `${amount.toLocaleString("fr-FR")}g`;
}

export function formatGoldCompact(amount: number): string {
  const abs = Math.abs(amount);
  return abs >= 1000 ? `${(abs / 1000).toFixed(1).replace(".", ",")}k` : String(abs);
}

export function formatGoldShort(diff: number): string {
  let sign = "";
  if (diff > 0) {
    sign = "+";
  } else if (diff < 0) {
    sign = "−";
  }
  return `${sign}${formatGoldCompact(diff)}`;
}

export function goldDiffTone(diff: number): string {
  if (diff > 0) {
    return "text-success";
  }
  return diff < 0 ? "text-error" : "text-base-content";
}

const PERCENT_SIGN = "\u202F%";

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
  if (ratio > 0 && ratio < 0.001) {
    return `< 0,1${PERCENT_SIGN}`;
  }
  return formatDecimalPercent(ratio);
}

const ELO_LABELS: Readonly<Record<EloBracket, string>> = {
  emeraldPlus: "Émeraude+",
  gold: "Or",
  allRanks: "Tous rangs",
};

export function formatEloLabel(elo: EloBracket): string {
  return t(ELO_LABELS[elo]);
}

export function formatGamesCount(games: number): string {
  const safe = Math.max(0, Math.floor(games));
  if (safe >= 1000) {
    return `${(safe / 1000).toFixed(1).replace(".", ",")}k parties`;
  }
  return `${String(safe)} ${safe <= 1 ? "partie" : "parties"}`;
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
  if (mode === null) {
    return t("Aucun mode");
  }
  return t(MODE_LABELS[mode]);
}

export function formatWidgetLabel(widget: OverlayWidget): string {
  return t(WIDGET_LABELS[widget]);
}

export function formatRoleLabel(role: PoolRoleKey): string {
  return ROLE_LABELS[role];
}

export function formatModifierPercent(multiplier: number): string {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return `0${PERCENT_SIGN}`;
  }
  return `${delta > 0 ? "+" : "−"}${String(Math.abs(delta))}${PERCENT_SIGN}`;
}

export function formatWinRatio(wins: number, games: number): string {
  return games > 0 ? formatPercent(wins / games) : `–${PERCENT_SIGN}`;
}
