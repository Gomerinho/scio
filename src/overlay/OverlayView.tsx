import { createSignal, For, Match, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import type {
  InGameState,
  MatchDecision,
  OverlayConfig,
  OverlayInteractionMode,
  OverlayWidget,
  WidgetLayout,
} from "../shared/types";
import { GoldThreatWidget } from "./GoldThreatWidget";
import { forwardOverlayClicks, publishHitRegions } from "./hit-regions";
import { ItemAdvisorWidget, type ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import { MayhemWidget } from "./MayhemWidget";
import { ObjectivesWidget, upcomingObjectives } from "./ObjectivesWidget";
import {
  ALL_WIDGETS,
  type CanvasSize,
  OpeningNoteSlot,
  OverlayModeBanners,
  PositionedWidgetFrame,
  type PointerOrigin,
  resolveWidgetLayout,
  startPointerTransform,
} from "./OverlayLayoutChrome";
import { SummonersWidget } from "./SummonersWidget";

export type { ItemAdvisorAiProps };

interface OverlayViewProps {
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

function isWidgetVisible(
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

function WidgetContent(props: {
  readonly widget: OverlayWidget;
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly interactive: boolean;
  readonly badges: boolean;
  readonly expanded: boolean;
  readonly onQuickAction: () => void;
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
            <SummonersWidget game={game()} decision={props.viewProps.decision} expanded={props.expanded} onQuickAction={props.onQuickAction} />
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

interface TransformRequest {
  readonly widget: OverlayWidget;
  readonly kind: "drag" | "resize";
  readonly origin: PointerOrigin;
  readonly rect: CanvasSize;
}

function OverlayCanvas(props: {
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly layoutFor: (widget: OverlayWidget) => WidgetLayout;
  readonly onTransform: (req: TransformRequest) => void;
  readonly onOpacity: (widget: OverlayWidget, opacity: number) => void;
}): JSX.Element {
  let canvasRef: HTMLDivElement | undefined;
  const editing = (): boolean => props.viewProps.mode === "edit";
  const interactive = (): boolean =>
    !props.viewProps.isStandaloneWindow || props.viewProps.mode !== "locked";
  const freePositioned = (): boolean => props.viewProps.isStandaloneWindow || editing();
  const badgesVisible = (): boolean =>
    props.viewProps.isStandaloneWindow &&
    props.viewProps.mode === "locked" &&
    (props.game?.mayhem?.cards.length ?? 0) > 0;

  onMount(() => {
    if (props.viewProps.isStandaloneWindow) {
      onCleanup(publishHitRegions());
      onCleanup(forwardOverlayClicks(() => props.viewProps.mode === "locked"));
    }
  });

  const triggerTransform = (
    widget: OverlayWidget,
    kind: "drag" | "resize",
    origin: PointerOrigin,
  ): void => {
    const rect = canvasRef?.getBoundingClientRect();
    if (rect !== undefined && rect.width > 0 && rect.height > 0) {
      props.onTransform({ widget, kind, origin, rect: { width: rect.width, height: rect.height } });
    }
  };

  return (
    <div
      ref={(el) => { canvasRef = el; }}
      style={{ opacity: String(props.viewProps.config.opacity) }}
      classList={{
        "relative min-h-[620px] w-full": freePositioned(),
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
                  onQuickAction={() => {
                    if (props.viewProps.isStandaloneWindow && props.viewProps.mode === "interactive") {
                      props.viewProps.onSetMode("locked");
                    }
                  }}
                />
              )}
            />
          </Show>
        )}
      </For>
    </div>
  );
}

export function OverlayView(props: OverlayViewProps): JSX.Element {
  const [draftLayouts, setDraftLayouts] = createSignal<Partial<Record<OverlayWidget, WidgetLayout>>>({});
  let stopTransform: (() => void) | undefined;

  onCleanup(() => {
    stopTransform?.();
    stopTransform = undefined;
  });

  const layoutFor = (widget: OverlayWidget): WidgetLayout =>
    resolveWidgetLayout(draftLayouts(), props.config.widgets, widget);

  const commitLayout = (widget: OverlayWidget, nextLayout: WidgetLayout): void => {
    setDraftLayouts((prev) => {
      const copy = { ...prev };
      delete copy[widget];
      return copy;
    });
    props.onUpdateOverlayConfig({ ...props.config, widgets: { ...props.config.widgets, [widget]: nextLayout } });
  };

  const handleTransform = (req: TransformRequest): void => {
    stopTransform?.();
    stopTransform = startPointerTransform({
      rect: req.rect,
      origin: req.origin,
      base: layoutFor(req.widget),
      kind: req.kind,
      onDraft: (layout) => { setDraftLayouts((prev) => ({ ...prev, [req.widget]: layout })); },
      onCommit: (layout) => { stopTransform = undefined; commitLayout(req.widget, layout); },
    });
  };

  return (
    <div class="relative flex flex-col">
      <Show when={props.mode !== "edit" && props.state}>
        {(game) => <OpeningNoteSlot game={game()} decision={props.decision} />}
      </Show>
      <OverlayModeBanners
        config={props.config}
        mode={props.mode}
        onUpdateOverlayConfig={props.onUpdateOverlayConfig}
        onSetMode={props.onSetMode}
      />
      <Show
        when={props.state !== null || props.mode === "edit"}
        fallback={
          <div class="scio-panel px-6 py-14 text-center">
            <h2 class="text-base font-semibold">Aucune partie en cours</h2>
            <p class="mt-1 text-sm text-base-content/60">
              Les widgets apparaîtront ici et en surimpression du jeu dès le chargement de la partie. Utilise « Disposer » pour les placer à l&apos;avance.
            </p>
          </div>
        }
      >
        <OverlayCanvas
          game={props.state}
          viewProps={props}
          layoutFor={layoutFor}
          onTransform={handleTransform}
          onOpacity={(widget, opacity) => { commitLayout(widget, { ...layoutFor(widget), opacity }); }}
        />
      </Show>
    </div>
  );
}
