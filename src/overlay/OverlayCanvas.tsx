import { For, onCleanup, onMount, Show, type JSX } from "solid-js";

import type { InGameState, OverlayWidget, WidgetLayout } from "../shared/types";
import { isBasketHighlighted, isWidgetDimmed } from "./adaptive-hud";
import { forwardOverlayClicks, publishHitRegions } from "./hit-regions";
import {
  ALL_WIDGETS,
  type CanvasSize,
  PositionedWidgetFrame,
  type PointerOrigin,
} from "./OverlayLayoutChrome";
import type { OverlayViewProps } from "./overlay-view-props";
import { ScaledStage } from "./ScaledStage";
import { isWidgetVisible, WidgetContent } from "./WidgetContent";

export interface TransformRequest {
  readonly widget: OverlayWidget;
  readonly kind: "drag" | "resize";
  readonly origin: PointerOrigin;
  readonly rect: CanvasSize;
}

export function OverlayCanvas(props: {
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly layoutFor: (widget: OverlayWidget) => WidgetLayout;
  readonly onTransform: (req: TransformRequest) => void;
  readonly onOpacity: (widget: OverlayWidget, opacity: number) => void;
}): JSX.Element {
  let canvasRef: HTMLDivElement | undefined;
  const editing = (): boolean => props.viewProps.mode === "edit";
  const interactive = (): boolean => !props.viewProps.isStandaloneWindow || props.viewProps.mode !== "locked";
  const engaged = (widget: OverlayWidget): boolean => editing() || interactive() || props.viewProps.hoveredWidget === widget;
  const freePositioned = (): boolean => props.viewProps.isStandaloneWindow || editing();
  const badgesVisible = (): boolean =>
    props.viewProps.isStandaloneWindow && props.viewProps.mode === "locked" && (props.game?.mayhem?.cards.length ?? 0) > 0;

  onMount(() => {
    if (props.viewProps.isStandaloneWindow) {
      onCleanup(publishHitRegions());
      onCleanup(forwardOverlayClicks(() => props.viewProps.mode === "locked"));
    }
  });

  const triggerTransform = (widget: OverlayWidget, kind: "drag" | "resize", origin: PointerOrigin): void => {
    const rect = canvasRef?.getBoundingClientRect();
    if (rect !== undefined && rect.width > 0 && rect.height > 0) {
      props.onTransform({ widget, kind, origin, rect: { width: rect.width, height: rect.height } });
    }
  };

  const relock = (): void => {
    if (props.viewProps.isStandaloneWindow && props.viewProps.mode === "interactive") {
      props.viewProps.onSetMode("locked");
    }
  };

  const scaled = (): boolean => editing() && !props.viewProps.isStandaloneWindow;

  const canvas = (): JSX.Element => (
    <div
      ref={(el) => { canvasRef = el; }}
      style={{ opacity: String(props.viewProps.config.opacity) }}
      classList={{
        "relative w-full": freePositioned(),
        "h-full": scaled(),
        "min-h-[620px]": freePositioned() && !scaled(),
        "min-h-screen": props.viewProps.isStandaloneWindow,
      }}
    >
      <For each={ALL_WIDGETS}>
        {(widget) => (
          <Show when={isWidgetVisible(props.viewProps.config, props.game, widget, editing())}>
            <PositionedWidgetFrame
              widget={widget}
              layout={props.layoutFor(widget)}
              editing={editing()}
              freePositioned={freePositioned()}
              dimmed={isWidgetDimmed(widget, props.game, props.viewProps, engaged(widget))}
              highlighted={isBasketHighlighted(widget, props.game, props.viewProps.decision)}
              onStartDrag={(origin) => { triggerTransform(widget, "drag", origin); }}
              onStartResize={(origin) => { triggerTransform(widget, "resize", origin); }}
              onOpacityChange={(opacity) => { props.onOpacity(widget, opacity); }}
              renderBody={() => (
                <WidgetContent
                  widget={widget}
                  game={props.game}
                  viewProps={props.viewProps}
                  interactive={interactive()}
                  badges={badgesVisible()}
                  expanded={!editing() && (interactive() || props.viewProps.hoveredWidget === widget)}
                  onQuickAction={relock}
                />
              )}
            />
          </Show>
        )}
      </For>
    </div>
  );

  return (
    <Show when={scaled()} fallback={canvas()}>
      <ScaledStage>{canvas}</ScaledStage>
    </Show>
  );
}

