import type { AppPhase, GameMode } from "./types";

const PHASE_LABELS: Record<AppPhase, string> = {
  idle: "Veille",
  client: "Client LoL",
  champSelect: "Champ Select",
  inGame: "En partie",
};

const MODE_LABELS: Record<GameMode, string> = {
  rankedSolo: "Ranked Solo/Duo",
  rankedFlex: "Ranked Flex",
  normalDraft: "Draft Normale",
  aram: "ARAM",
  aramMayhem: "ARAM: Mayhem",
};

export function formatGameTime(totalSeconds: number): string {
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
}

export function formatGold(amount: number): string {
  return `${amount.toLocaleString("fr-FR")}g`;
}

export function formatGoldDiff(diff: number): string {
  const prefix = diff > 0 ? "+" : "";
  return `${prefix}${diff.toLocaleString("fr-FR")}g`;
}

export function formatPhaseLabel(phase: AppPhase): string {
  return PHASE_LABELS[phase];
}

export function formatModeLabel(mode: GameMode | null): string {
  if (mode === null) {
    return "Aucun mode";
  }
  return MODE_LABELS[mode];
}

export function formatModifierPercent(multiplier: number): string {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "0%";
  }
  return `${delta > 0 ? "+" : ""}${String(delta)}%`;
}
