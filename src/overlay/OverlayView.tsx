import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { configForMode, isAramGame, mergeModeConfig } from "../shared/format";
import { closeItemCards } from "../shared/ItemIcon";
import { setOverlayHitRegions, subscribeOverlayClick, type HitRegion } from "../shared/ipc";
import type { FocusCue, InGameState, OverlayConfig, OverlayWidget, WidgetLayout } from "../shared/types";
import { DIMMED_FACTOR, isBasketHighlighted, isWidgetDimmed, mergeFocusCandidate, stabilizeFocus } from "./adaptive-hud";
import { clampToFrame, measureFrame, type CanvasSize, type FrameSize, type PointerOrigin } from "./frame-bounds";
import type { ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import {
  ALL_WIDGETS, OpeningNoteSlot, OverlayModeBanners, PositionedWidgetFrame,
  resolveWidgetLayout, ScaledStage, startPointerTransform,
} from "./OverlayLayoutChrome";
import { isWidgetVisible, WidgetContent, type OverlayViewProps } from "./WidgetContent";

export type { ItemAdvisorAiProps };

const MIN_MEASURE_INTERVAL_MS = 250;

interface TransformRequest {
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

function measureHitRegions(): readonly HitRegion[] {
  return ALL_WIDGETS.flatMap((widget) =>
    [...document.querySelectorAll(`[data-widget="${widget}"] .scio-surface:not(.pointer-events-none)`)].map((surface) => {
      const rect = surface.getBoundingClientRect();
      return { widget, x: rect.left / window.innerWidth, y: rect.top / window.innerHeight, width: rect.width / window.innerWidth, height: rect.height / window.innerHeight };
    }),
  );
}

function syncSurfaceObserver(observed: Set<Element>, resizeObserver: ResizeObserver): void {
  const current = new Set(document.querySelectorAll("[data-widget] .scio-surface"));
  for (const el of observed) {
    if (!current.has(el)) { resizeObserver.unobserve(el); observed.delete(el); }
  }
  for (const el of current) {
    if (!observed.has(el)) { resizeObserver.observe(el); observed.add(el); }
  }
}

function publishHitRegions(): () => void {
  let lastSent = "";
  let timer = 0;
  let lastRun = 0;
  const publish = (): void => {
    timer = 0;
    lastRun = performance.now();
    const regions = measureHitRegions();
    const serialized = JSON.stringify(regions);
    if (serialized !== lastSent) { lastSent = serialized; void setOverlayHitRegions(regions); }
  };
  const schedule = (): void => {
    if (timer === 0) { timer = window.setTimeout(publish, Math.max(0, MIN_MEASURE_INTERVAL_MS - (performance.now() - lastRun))); }
  };
  const observed = new Set<Element>();
  const resizeObserver = new ResizeObserver(schedule);
  const observer = new MutationObserver((records) => {
    const childChanged = records.some((record) => record.type === "childList");
    if (childChanged) { syncSurfaceObserver(observed, resizeObserver); }
    if (childChanged || records.some((record) => record.target instanceof HTMLElement && record.target.dataset["widget"] !== undefined)) {
      schedule();
    }
  });
  observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["style"] });
  syncSurfaceObserver(observed, resizeObserver);
  window.addEventListener("resize", schedule);
  schedule();
  return () => {
    observer.disconnect();
    resizeObserver.disconnect();
    observed.clear();
    window.removeEventListener("resize", schedule);
    window.clearTimeout(timer);
    void setOverlayHitRegions([]);
  };
}

function forwardOverlayClicks(isLocked: () => boolean): () => void {
  const unlisten = subscribeOverlayClick(({ x, y }) => {
    if (!isLocked()) { return; }
    const button = document.elementFromPoint(x * window.innerWidth, y * window.innerHeight)?.closest("button");
    if (button?.disabled === false) { button.click(); }
  });
  return () => { void unlisten.then((stop) => { stop(); }); };
}

function resolveBaseFocus(
  prev: { readonly matchKey: string; readonly cue: FocusCue | null },
  matchKey: string,
  flash: FocusCue | null,
  visible: (widget: OverlayWidget) => boolean,
): FocusCue | null {
  const cue = prev.matchKey === matchKey ? prev.cue : null;
  if (cue === null || !visible(cue.widget)) { return null; }
  return cue.textKey === "focus.flashSoon" && flash === null ? null : cue;
}

function useActiveFocus(
  props: OverlayCanvasProps,
  editing: () => boolean,
  badgesVisible: () => boolean,
  flashCue: () => FocusCue | null,
): {
  readonly focus: () => FocusCue | null;
  readonly hudView: () => { readonly decision: OverlayViewProps["decision"]; readonly config: OverlayViewProps["config"]; readonly focus: FocusCue | null };
} {
  const state = createMemo<{ readonly matchKey: string; readonly cue: FocusCue | null }>(
    (prev) => {
      const game = props.game;
      if (!props.viewProps.config.adaptiveHud || editing() || game === null) { return { matchKey: "", cue: null }; }
      const matchKey = `${game.activeChampion}:${String(game.players.length)}`;
      const flash = flashCue();
      const visible = (widget: OverlayWidget): boolean =>
        isWidgetVisible(props.viewProps.config, game, widget, false) && !(widget === "mayhem" && badgesVisible());
      const base = resolveBaseFocus(prev, matchKey, flash, visible);
      const merged = mergeFocusCandidate(props.viewProps.decision?.focus ?? null, flash);
      const next = merged !== null && visible(merged.widget) ? merged : null;
      return { matchKey, cue: stabilizeFocus(base, next, game.gameTimeSec) };
    },
    { matchKey: "", cue: null },
  );
  return { focus: () => state().cue, hudView: () => ({ decision: props.viewProps.decision, config: props.viewProps.config, focus: state().cue }) };
}

function OverlayCanvas(props: OverlayCanvasProps): JSX.Element {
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
  createEffect(() => {
    if (props.viewProps.isStandaloneWindow && props.viewProps.mode === "locked") { closeItemCards(); }
  });

  const triggerTransform = (widget: OverlayWidget, kind: "drag" | "resize", origin: PointerOrigin): void => {
    const rect = canvasRef?.getBoundingClientRect();
    if (rect !== undefined && rect.width > 0 && rect.height > 0) {
      const size = measureFrame(() => canvasRef?.querySelector<HTMLElement>(`[data-widget="${widget}"]`));
      props.onTransform({ widget, kind, origin, rect: { width: rect.width, height: rect.height }, size });
    }
  };
  const relock = (): void => {
    if (props.viewProps.isStandaloneWindow && props.viewProps.mode === "interactive") { props.viewProps.onSetMode("locked"); }
  };
  const scaled = (): boolean => editing() && !props.viewProps.isStandaloneWindow;

  const canvas = (): JSX.Element => (
    <div
      ref={(el) => { canvasRef = el; }}
      style={{ "--scio-canvas-fill": String(props.viewProps.config.opacity) }}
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
                  widget={widget} game={props.game} viewProps={props.viewProps}
                  interactive={interactive()} badges={badgesVisible()}
                  expanded={!editing() && (interactive() || props.viewProps.hoveredWidget === widget)}
                  onQuickAction={relock} onFlashCue={(cue) => { setFlashCue(cue); }}
                />
              )}
            />
          </Show>
        )}
      </For>
    </div>
  );

  return <Show when={scaled()} fallback={canvas()}><ScaledStage>{canvas}</ScaledStage></Show>;
}

function OverlayViewBody(props: OverlayViewProps & { readonly aram: boolean; readonly onAramChange: (aram: boolean) => void }): JSX.Element {
  const [draftLayouts, setDraftLayouts] = createSignal<Partial<Record<OverlayWidget, WidgetLayout>>>({});
  let stopTransform: (() => void) | undefined;
  onCleanup(() => { stopTransform?.(); stopTransform = undefined; });
  const layoutFor = (widget: OverlayWidget): WidgetLayout => resolveWidgetLayout(draftLayouts(), props.config.widgets, widget);
  const commitLayout = (widget: OverlayWidget, nextLayout: WidgetLayout): void => {
    setDraftLayouts((prev) => { const copy = { ...prev }; delete copy[widget]; return copy; });
    props.onUpdateOverlayConfig({ ...props.config, widgets: { ...props.config.widgets, [widget]: nextLayout } });
  };
  const handleTransform = (req: TransformRequest): void => {
    stopTransform?.();
    stopTransform = startPointerTransform({
      rect: req.rect, size: req.size, origin: req.origin, base: clampToFrame(layoutFor(req.widget), req.size), kind: req.kind,
      onDraft: (layout) => { setDraftLayouts((prev) => ({ ...prev, [req.widget]: layout })); },
      onCommit: (layout) => { stopTransform = undefined; commitLayout(req.widget, layout); },
    });
  };
  return (
    <div class="scio-overlay relative flex flex-col">
      <Show when={props.mode !== "edit" && props.state}>{(game) => <OpeningNoteSlot game={game()} decision={props.decision} />}</Show>
      <div classList={{ "pointer-events-none absolute inset-x-0 bottom-[17%] z-20 flex justify-center": props.isStandaloneWindow }}>
        <OverlayModeBanners config={props.config} mode={props.mode} aram={props.aram} onAramChange={props.onAramChange} onUpdateOverlayConfig={props.onUpdateOverlayConfig} onSetMode={props.onSetMode} />
      </div>
      <Show
        when={props.state !== null || props.mode === "edit"}
        fallback={
          <div class="scio-panel px-6 py-14 text-center">
            <h2 class="text-base font-semibold">Aucune partie en cours</h2>
            <p class="mt-1 text-sm text-base-content/60">Les widgets apparaîtront ici et en surimpression du jeu dès le chargement de la partie. Utilise « Disposer » pour les placer à l&apos;avance.</p>
          </div>
        }
      >
        <OverlayCanvas game={props.state} viewProps={props} layoutFor={layoutFor} onTransform={handleTransform} onOpacity={(widget, opacity) => { commitLayout(widget, { ...layoutFor(widget), opacity }); }} />
      </Show>
    </div>
  );
}

export function OverlayView(props: OverlayViewProps): JSX.Element {
  const [editAram, setEditAram] = createSignal<boolean | null>(null);
  const aram = (): boolean => (props.mode === "edit" ? editAram() : null) ?? isAramGame(props.state);
  createEffect(() => { if (props.mode !== "edit") { setEditAram(null); } });
  return (
    <OverlayViewBody
      {...props}
      config={configForMode(props.config, aram())}
      aram={aram()}
      onAramChange={(next) => { setEditAram(next); }}
      onUpdateOverlayConfig={(next: OverlayConfig) => { props.onUpdateOverlayConfig(mergeModeConfig(props.config, aram(), next)); }}
    />
  );
}
