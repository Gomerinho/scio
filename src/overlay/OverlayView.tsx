import { createSignal, For, Match, onCleanup, Show, Switch, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import type {
  InGameState,
  MatchDecision,
  OverlayConfig,
  OverlayInteractionMode,
  OverlayWidget,
  WidgetLayout,
} from "../shared/types";
import { GoldThreatWidget } from "./GoldThreatWidget";
import { ItemAdvisorWidget, type ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import { MayhemWidget } from "./MayhemWidget";
import { ObjectivesWidget, upcomingObjectives } from "./ObjectivesWidget";
import {
  ALL_WIDGETS,
  type CanvasSize,
  EditToolbar,
  PositionedWidgetFrame,
  type PointerOrigin,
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
  readonly targetItemId: number | null;
  readonly isStandaloneWindow: boolean;
  readonly onSelectTargetItem: (itemId: number | null) => void;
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
    return editing || upcomingObjectives(game).length > 0;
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
            <GoldThreatWidget game={game()} decision={props.viewProps.decision} interactive={props.interactive} />
          </Match>
          <Match when={props.widget === "objectives"}>
            <ObjectivesWidget game={game()} soundAlerts={props.viewProps.config.soundAlerts} />
          </Match>
          <Match when={props.widget === "items"}>
            <ItemAdvisorWidget
              game={game()}
              decision={props.viewProps.decision}
              ai={props.viewProps.ai}
              targetItemId={props.viewProps.targetItemId}
              interactive={props.interactive}
              onSelectTarget={props.viewProps.onSelectTargetItem}
              onQuickAction={props.onQuickAction}
            />
          </Match>
          <Match when={props.widget === "summoners"}>
            <SummonersWidget game={game()} decision={props.viewProps.decision} onQuickAction={props.onQuickAction} />
          </Match>
          <Match when={props.widget === "mayhem"}>
            <MayhemWidget
              game={game()}
              decision={props.viewProps.decision}
              aiProvider={props.viewProps.ai.provider}
              aiPrefsKey={props.viewProps.ai.prefsKey}
              interactive={props.interactive}
              onRerollAugments={props.viewProps.onRerollAugments}
            />
          </Match>
        </Switch>
      )}
    </Show>
  );
}

function OverlayModeBanners(props: {
  readonly config: OverlayConfig;
  readonly mode: OverlayInteractionMode;
  readonly onUpdateOverlayConfig: (next: OverlayConfig) => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  return (
    <>
      <Show when={props.mode === "edit"}>
        <EditToolbar
          config={props.config}
          onToggleWidget={(widget) => {
            const enabled = props.config.enabledWidgets.includes(widget);
            const enabledWidgets = enabled
              ? props.config.enabledWidgets.filter((entry) => entry !== widget)
              : [...props.config.enabledWidgets, widget];
            props.onUpdateOverlayConfig({ ...props.config, enabledWidgets });
          }}
          onResetLayouts={() => { props.onUpdateOverlayConfig({ ...props.config, widgets: DEFAULT_WIDGET_LAYOUTS }); }}
          onFinish={() => { props.onSetMode("locked"); }}
        />
      </Show>
      <Show when={props.mode === "interactive"}>
        <div class="scio-surface mb-2 flex w-fit items-center gap-3 rounded-box px-3 py-1 text-xs">
          <span class="h-1.5 w-1.5 rounded-full bg-primary" />
          <span class="font-semibold text-primary">Interactif</span>
          <button type="button" class="text-base-content/70 hover:text-base-content" onClick={() => { props.onSetMode("locked"); }}>
            Verrouiller <kbd class="scio-kbd">Échap</kbd>
          </button>
        </div>
      </Show>
    </>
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
        "grid w-full max-w-[720px] grid-cols-1 items-start gap-3 sm:grid-cols-2": !freePositioned(),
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

function resolveWidgetLayout(
  drafts: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  saved: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  widget: OverlayWidget,
): WidgetLayout {
  return drafts[widget] ?? saved[widget] ?? DEFAULT_WIDGET_LAYOUTS[widget];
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
    <div class="flex flex-col">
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
