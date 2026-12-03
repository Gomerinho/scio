import type { FocusCue, FocusPriority } from "../shared/decision-types";
import { t } from "../shared/i18n";
import type { InGameState, MatchDecision, OverlayWidget } from "../shared/types";

export const FOCUS_HOLD_SEC = 5;

const PRIORITY_RANK: Readonly<Record<FocusPriority, number>> = {
  other: 1,
  itemThreat: 2,
  spikeOrBack: 3,
  objectiveWindow: 4,
  immediateDanger: 5,
};

const FOCUS_TEMPLATES: Readonly<Record<string, string>> = {
  "focus.enemyLevelSpike": "{champion} niv. {level}",
  "focus.enemyItemSpike": "{champion} : {item}",
  "focus.enemyBuff": "{label} ennemi ({seconds} s)",
  "focus.combatThreat": "Menace : {champion}",
  "focus.backObjective": "Back maintenant : {gold} g, {objective} dans {seconds} s",
  "focus.objectiveSoon": "{objective} dans {seconds} s",
  "focus.backSpike": "Back : {item} ({gold} g)",
  "focus.buySpike": "Acheter {item} ({gold} g)",
  "focus.antiHeal": "Anti-soin maintenant",
  "focus.qssNow": "QSS maintenant",
  "focus.hexdrinkerNow": "Hexdrinker maintenant",
  "focus.seekersNow": "Protège-bras maintenant",
  "focus.threatAlert": "{alert}",
  "focus.mayhemReroll": "Relancer les augments",
  "focus.mayhemPick": "Augment : {name}",
  "focus.skillUp": "Monter {skill}",
  "focus.allyBuff": "{label} actif ({seconds} s)",
  "focus.flashSoon": "Flash {role} revient dans {seconds} s",
};

function formatArg(key: string, value: string): string {
  if (key === "gold") {
    const parsed = Number(value);
    if (Number.isFinite(parsed)) {
      return parsed.toLocaleString("fr-FR");
    }
  }
  return value;
}

export function formatFocusCue(cue: FocusCue): string {
  const raw = FOCUS_TEMPLATES[cue.textKey] ?? cue.textKey;
  const template = t(raw);
  return template.replaceAll(/\{(\w+)\}/gu, (_match, key: string) => {
    const value = cue.args[key];
    return value === undefined ? "" : formatArg(key, value);
  });
}

export function mergeFocusCandidate(primary: FocusCue | null, secondary: FocusCue | null): FocusCue | null {
  if (primary === null) {
    return secondary;
  }
  if (secondary === null) {
    return primary;
  }
  return PRIORITY_RANK[secondary.priority] > PRIORITY_RANK[primary.priority] ? secondary : primary;
}

export function stabilizeFocus(
  previous: FocusCue | null,
  candidate: FocusCue | null,
  nowSec: number,
): FocusCue | null {
  if (previous === null) {
    return candidate;
  }
  const clockRewound = nowSec + FOCUS_HOLD_SEC < previous.expiresAtSec;
  if (clockRewound || nowSec >= previous.expiresAtSec) {
    return candidate;
  }
  if (candidate !== null && PRIORITY_RANK[candidate.priority] > PRIORITY_RANK[previous.priority]) {
    return candidate;
  }
  if (candidate !== null && candidate.widget === previous.widget && candidate.textKey === previous.textKey) {
    return { ...candidate, expiresAtSec: previous.expiresAtSec };
  }
  return previous;
}

function isCritical(widget: OverlayWidget, game: InGameState, decision: MatchDecision | null): boolean {
  if (widget === "summoners") {
    return true;
  }
  if (widget === "items") {
    return decision?.spikeReady === true;
  }
  return widget === "mayhem" && (game.mayhem?.cards.length ?? 0) > 0;
}

export function isWidgetDimmed(
  widget: OverlayWidget,
  game: InGameState | null,
  view: {
    readonly decision: MatchDecision | null;
    readonly config: { readonly adaptiveHud: boolean };
    readonly focus?: FocusCue | null;
  },
  engaged: boolean,
): boolean {
  if (!view.config.adaptiveHud || engaged) {
    return false;
  }
  if (view.focus !== undefined && view.focus !== null) {
    return view.focus.widget !== widget;
  }
  return game?.inCombat === true && !isCritical(widget, game, view.decision);
}

export function isBasketHighlighted(widget: OverlayWidget, game: InGameState | null, decision: MatchDecision | null): boolean {
  return widget === "items" && game?.inCombat === false && decision?.spikeReady === true;
}

export function isWidgetHighlighted(
  widget: OverlayWidget,
  game: InGameState | null,
  view: {
    readonly decision: MatchDecision | null;
    readonly config: { readonly adaptiveHud: boolean };
    readonly focus: FocusCue | null;
  },
): boolean {
  if (view.config.adaptiveHud && view.focus !== null) {
    return view.focus.widget === widget;
  }
  return isBasketHighlighted(widget, game, view.decision);
}
