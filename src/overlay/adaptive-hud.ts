import type { InGameState, MatchDecision, OverlayWidget } from "../shared/types";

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
  view: { readonly decision: MatchDecision | null; readonly config: { readonly adaptiveHud: boolean } },
  engaged: boolean,
): boolean {
  return (
    view.config.adaptiveHud &&
    !engaged &&
    game?.inCombat === true &&
    !isCritical(widget, game, view.decision)
  );
}

export function isBasketHighlighted(widget: OverlayWidget, game: InGameState | null, decision: MatchDecision | null): boolean {
  return widget === "items" && game?.inCombat === false && decision?.spikeReady === true;
}
