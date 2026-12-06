import { Match, Show, Switch, type JSX } from "solid-js";

import type { FocusCue } from "../shared/decision-types";
import { formatWidgetLabel } from "../shared/format";
import type { InGameState, MatchDecision, OverlayConfig, OverlayInteractionMode, OverlayWidget } from "../shared/types";
import { GoldThreatWidget } from "./GoldThreatWidget";
import { ItemAdvisorWidget, type ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import { MayhemWidget } from "./MayhemWidget";
import { ObjectivesWidget, upcomingObjectives } from "./ObjectivesWidget";
import { SummonersWidget } from "./SummonersWidget";

export interface OverlayViewProps {
  readonly state: InGameState | null;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly config: OverlayConfig;
  readonly mode: OverlayInteractionMode;
  readonly hoveredWidget: OverlayWidget | null;
  readonly isStandaloneWindow: boolean;
  readonly onSelectTargetItem: (itemId: number | null) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
  readonly onUpdateOverlayConfig: (next: OverlayConfig) => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}

export function isWidgetVisible(
  config: OverlayConfig,
  game: InGameState | null,
  widget: OverlayWidget,
  editing: boolean,
): boolean {
  if (!config.enabledWidgets.includes(widget)) {
    return false;
  }
  if (game === null) {
    return true;
  }
  if (widget === "objectives") {
    return editing || upcomingObjectives(game).length > 0 || game.activeTimers.length > 0;
  }
  if (widget === "mayhem") {
    return game.aramModifiers !== null;
  }
  return true;
}

export function WidgetContent(props: {
  readonly widget: OverlayWidget;
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly interactive: boolean;
  readonly badges: boolean;
  readonly expanded: boolean;
  readonly onQuickAction: () => void;
  readonly onFlashCue: (cue: FocusCue | null) => void;
}): JSX.Element {
  return (
    <Show
      when={props.game}
      fallback={
        <section class="scio-surface rounded-box px-3 py-6 text-center">
          <span class="scio-label">{formatWidgetLabel(props.widget)}</span>
        </section>
      }
    >
      {(game) => (
        <Switch>
          <Match when={props.widget === "goldDiff"}>
            <GoldThreatWidget game={game()} decision={props.viewProps.decision} expanded={props.expanded} />
          </Match>
          <Match when={props.widget === "objectives"}>
            <ObjectivesWidget game={game()} expanded={props.expanded} soundAlerts={props.viewProps.config.soundAlerts} />
          </Match>
          <Match when={props.widget === "items"}>
            <ItemAdvisorWidget
              game={game()}
              decision={props.viewProps.decision}
              ai={props.viewProps.ai}
              expanded={props.expanded}
              onSelectTarget={props.viewProps.onSelectTargetItem}
              onSelectPage={props.viewProps.onSelectBuildPage}
              onQuickAction={props.onQuickAction}
            />
          </Match>
          <Match when={props.widget === "summoners"}>
            <SummonersWidget
              game={game()}
              decision={props.viewProps.decision}
              expanded={props.expanded}
              soundAlerts={props.viewProps.config.soundAlerts}
              onQuickAction={props.onQuickAction}
              onFlashCue={props.onFlashCue}
            />
          </Match>
          <Match when={props.widget === "mayhem"}>
            <MayhemWidget
              game={game()}
              decision={props.viewProps.decision}
              aiProvider={props.viewProps.ai.provider}
              aiPrefsKey={props.viewProps.ai.prefsKey}
              interactive={props.interactive}
              badges={props.badges}
              expanded={props.expanded}
              showTopAugments
              onRerollAugments={props.viewProps.onRerollAugments}
            />
          </Match>
        </Switch>
      )}
    </Show>
  );
}
