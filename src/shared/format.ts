import type { AppPhase, GameMode } from "./types";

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
  switch (phase) {
    case "idle":
      return "Veille";
    case "client":
      return "Client LoL";
    case "champSelect":
      return "Champ Select";
    case "inGame":
      return "En partie";
  }
}

export function formatModeLabel(mode: GameMode | null): string {
  if (mode === null) {
    return "Aucun mode";
  }
  switch (mode) {
    case "rankedSolo":
      return "Ranked Solo/Duo";
    case "rankedFlex":
      return "Ranked Flex";
    case "normalDraft":
      return "Draft Normale";
    case "aram":
      return "ARAM";
    case "aramMayhem":
      return "ARAM: Mayhem";
  }
}

export function formatModifierPercent(multiplier: number): string {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "0%";
  }
  return `${delta > 0 ? "+" : ""}${String(delta)}%`;
}
