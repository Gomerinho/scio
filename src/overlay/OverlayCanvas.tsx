import { createMemo, createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import type { FocusCue } from "../shared/decision-types";
import type { InGameState, OverlayWidget, WidgetLayout } from "../shared/types";
import {
  DIMMED_FACTOR,
  isBasketHighlighted,
  isWidgetDimmed,
  mergeFocusCandidate,
  stabilizeFocus,
} from "./adaptive-hud";
import { forwardOverlayClicks, publishHitRegions } from "./hit-regions";
import { type CanvasSize, type FrameSize, measureFrame, type PointerOrigin } from "./frame-bounds";
import { ALL_WIDGETS, PositionedWidgetFrame } from "./OverlayLayoutChrome";
import type { OverlayViewProps } from "./overlay-view-props";
import { ScaledStage } from "./ScaledStage";
import { isWidgetVisible, WidgetContent } from "./WidgetContent";

export interface TransformRequest {
  readonly widget: OverlayWidget;
  readonly kind: "drag" | "resize";
  readonly origin: PointerOrigin;
  readonly rect: CanvasSize;
  readonly size: FrameSize | null;
}

interface OverlayCanvasProps {
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly layoutFor: (widget: OverlayWidget) => WidgetLayout;
  readonly onTransform: (req: TransformRequest) => void;
  readonly onOpacity: (widget: OverlayWidget, opacity: number) => void;
}

interface HudView {
  readonly decision: OverlayViewProps["decision"];
  readonly config: OverlayViewProps["config"];
  readonly focus: FocusCue | null;
}

function isFocusTargetVisible(
  props: OverlayCanvasProps,
  badgesVisible: boolean,
  game: InGameState,
  widget: OverlayWidget,
): boolean {
  return isWidgetVisible(props.viewProps.config, game, widget, false) && !(widget === "mayhem" && badgesVisible);
}

function resolveBaseFocus(
  prev: { readonly matchKey: string; readonly cue: FocusCue | null },
  matchKey: string,
  flash: FocusCue | null,
  visible: (widget: OverlayWidget) => boolean,
): FocusCue | null {
  const cue = prev.matchKey === matchKey ? prev.cue : null;
  if (cue === null || !visible(cue.widget)) {
    return null;
  }
  return cue.textKey === "focus.flashSoon" && flash === null ? null : cue;
}

function useActiveFocus(
  props: OverlayCanvasProps,
  editing: () => boolean,
  badgesVisible: () => boolean,
  flashCue: () => FocusCue | null,
): { readonly focus: () => FocusCue | null; readonly hudView: () => HudView } {
  const state = createMemo<{ readonly matchKey: string; readonly cue: FocusCue | null }>(
    (prev) => {
      const game = props.game;
      if (!props.viewProps.config.adaptiveHud || editing() || game === null) {
        return { matchKey: "", cue: null };
      }
      const matchKey = `${game.activeChampion}:${String(game.players.length)}`;
      const flash = flashCue();
      const visible = (widget: OverlayWidget): boolean => isFocusTargetVisible(props, badgesVisible(), game, widget);
      const base = resolveBaseFocus(prev, matchKey, flash, visible);
      const merged = mergeFocusCandidate(props.viewProps.decision?.focus ?? null, flash);
      const next = merged !== null && visible(merged.widget) ? merged : null;
      return { matchKey, cue: stabilizeFocus(base, next, game.gameTimeSec) };
    },
    { matchKey: "", cue: null },
  );
  return {
    focus: () => state().cue,
    hudView: () => ({ decision: props.viewProps.decision, config: props.viewProps.config, focus: state().cue }),
  };
}

export function OverlayCanvas(props: OverlayCanvasProps): JSX.Element {
  let canvasRef: HTMLDivElement | undefined;
  const editing = (): boolean => props.viewProps.mode === "edit";
  const interactive = (): boolean => !props.viewProps.isStandaloneWindow || props.viewProps.mode !== "locked";
  const engaged = (widget: OverlayWidget): boolean => editing() || interactive() || props.viewProps.hoveredWidget === widget;
  const freePositioned = (): boolean => props.viewProps.isStandaloneWindow || editing();
  const badgesVisible = (): boolean =>
    props.viewProps.isStandaloneWindow && props.viewProps.mode === "locked" && (props.game?.mayhem?.cards.length ?? 0) > 0;
  const [flashCue, setFlashCue] = createSignal<FocusCue | null>(null);
  const { focus: activeFocus, hudView } = useActiveFocus(props, editing, badgesVisible, flashCue);

  onMount(() => {
    if (props.viewProps.isStandaloneWindow) {
      onCleanup(publishHitRegions());
      onCleanup(forwardOverlayClicks(() => props.viewProps.mode === "locked"));
    }
  });

  const triggerTransform = (widget: OverlayWidget, kind: "drag" | "resize", origin: PointerOrigin): void => {
    const rect = canvasRef?.getBoundingClientRect();
    if (rect !== undefined && rect.width > 0 && rect.height > 0) {
      const size = measureFrame(() => canvasRef?.querySelector<HTMLElement>(`[data-widget="${widget}"]`));
      props.onTransform({ widget, kind, origin, rect: { width: rect.width, height: rect.height }, size });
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
        "h-[calc(100vh-1rem)]": props.viewProps.isStandaloneWindow,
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
              dimFactor={isWidgetDimmed(widget, props.game, hudView(), engaged(widget)) ? DIMMED_FACTOR : 1}
              highlighted={activeFocus() === null && isBasketHighlighted(widget, props.game, props.viewProps.decision)}
              focus={activeFocus()?.widget === widget ? activeFocus() : null}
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
                  onFlashCue={(cue) => { setFlashCue(cue); }}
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

