import type { AppPhase, GameMode, ItemSlot, OverlayWidget, PoolRoleKey } from "./types";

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

const SLOT_LABELS: Readonly<Record<ItemSlot, string>> = {
  boots: "Bottes",
  slot1: "Slot 1 (Core)",
  slot2: "Slot 2 (Core)",
  slot3: "Slot 3 (Adaptatif)",
  slot4: "Slot 4 (Adaptatif)",
  slot5: "Slot 5 (Adaptatif)",
};

const WIDGET_LABELS: Readonly<Record<OverlayWidget, string>> = {
  goldDiff: "Gold & Menace",
  objectives: "Objectifs",
  items: "Items & Back",
  summoners: "Summoners",
  mayhem: "ARAM / Mayhem",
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

export function formatGoldDiff(diff: number): string {
  const prefix = diff > 0 ? "+" : "";
  return `${prefix}${diff.toLocaleString("fr-FR")}g`;
}

export function formatPercent(ratio: number): string {
  return `${String(Math.round(ratio * 100))}%`;
}

export function formatWinRate(ratio: number): string {
  return `${(ratio * 100).toFixed(1)}%`;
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

export function formatSlotLabel(slot: ItemSlot): string {
  return SLOT_LABELS[slot];
}

export function formatWidgetLabel(widget: OverlayWidget): string {
  return WIDGET_LABELS[widget];
}

export function formatRoleLabel(role: PoolRoleKey): string {
  return ROLE_LABELS[role];
}

export function formatModifierPercent(multiplier: number): string {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "0%";
  }
  return `${delta > 0 ? "+" : ""}${String(delta)}%`;
}
