import { createSignal, onCleanup, onMount, Show, type Accessor, type JSX } from "solid-js";

import { formatPercent, formatWidgetLabel } from "../shared/format";
import { Icon } from "../shared/Icon";
import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import { OpeningMatchupNote } from "../shared/MatchupNote";
import { ModeSwitch } from "../shared/SegmentedControl";
import type { FocusCue, InGameState, MatchDecision, OverlayConfig, OverlayInteractionMode, OverlayWidget, WidgetLayout } from "../shared/types";
import { formatFocusCue } from "./adaptive-hud";
import { type CanvasSize, clamp, clampToFrame, type FrameSize, maxOffset, observeFrame, type PointerOrigin } from "./frame-bounds";

export const ALL_WIDGETS: readonly OverlayWidget[] = ["goldDiff", "objectives", "items", "summoners", "mayhem"];
export const STAGE_WIDTH = 1280;
const STAGE_HEIGHT = 720;

export function ScaledStage(props: { readonly children: (scale: Accessor<number>) => JSX.Element }): JSX.Element {
  const [scale, setScale] = createSignal(1);
  let host: HTMLDivElement | undefined;
  onMount(() => {
    if (host === undefined) { return; }
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) { setScale(entry.contentRect.width / STAGE_WIDTH); }
    });
    observer.observe(host);
    onCleanup(() => { observer.disconnect(); });
  });
  return (
    <div ref={(el) => { host = el; }} class="w-full overflow-hidden rounded-box border border-line bg-panel" style={{ height: `${String(STAGE_HEIGHT * scale())}px` }}>
      <div class="origin-top-left" style={{ width: `${String(STAGE_WIDTH)}px`, height: `${String(STAGE_HEIGHT)}px`, transform: `scale(${String(scale())})` }}>
        {props.children(scale)}
      </div>
    </div>
  );
}

export function HoverPanel(props: { readonly class: string; readonly renderBody: () => JSX.Element }): JSX.Element {
  const [placement, setPlacement] = createSignal("top-full left-0");
  let panelRef: HTMLDivElement | undefined;
  onMount(() => {
    const anchor = panelRef?.offsetParent?.getBoundingClientRect();
    if (anchor !== undefined) {
      const vertical = anchor.top < window.innerHeight / 2 ? "top-full" : "bottom-full";
      const horizontal = anchor.left + anchor.width / 2 < window.innerWidth / 2 ? "left-0" : "right-0";
      setPlacement(`${vertical} ${horizontal}`);
    }
  });
  return (
    <div ref={(el) => { panelRef = el; }} class={`scio-surface scio-hover absolute z-10 rounded-box px-2 py-1.5 ${placement()} ${props.class}`}>
      {props.renderBody()}
    </div>
  );
}

const SKILL_UP_CUE = "focus.skillUp";
const CUES_WITH_HEADER = new Set(["focus.antiHeal", "focus.qssNow", "focus.hexdrinkerNow", "focus.seekersNow"]);

function focusFrameClass(widget: OverlayWidget, editing: boolean): string {
  if (editing) { return "w-full"; }
  return widget === "objectives" ? "w-fit max-w-full ml-auto" : "w-fit max-w-full";
}

function focusAccent(focus: FocusCue | null, highlighted: boolean): "danger" | "signal" | "gold" | undefined {
  if (focus !== null) { return focus.priority === "immediateDanger" ? "danger" : "signal"; }
  return highlighted ? "gold" : undefined;
}

function WidgetFocusHeader(props: { readonly widget: OverlayWidget; readonly cue: FocusCue }): JSX.Element {
  const danger = (): boolean => props.cue.priority === "immediateDanger";
  return (
    <div role="status" class="scio-focus-tab pointer-events-none tabular-nums" classList={{ "ml-auto": props.widget === "objectives" }}>
      <Icon name={danger() ? "alert" : "chevronUp"} size={12} class={danger() ? "text-error" : "text-signal"} />
      <span class="truncate">{formatFocusCue(props.cue)}</span>
    </div>
  );
}

export function startPointerTransform(args: {
  readonly rect: CanvasSize;
  readonly size: FrameSize | null;
  readonly origin: PointerOrigin;
  readonly base: WidgetLayout;
  readonly kind: "drag" | "resize";
  readonly onDraft: (layout: WidgetLayout) => void;
  readonly onCommit: (layout: WidgetLayout) => void;
}): () => void {
  const max = maxOffset(args.size);
  let latest = args.base;
  const stop = (): void => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
  };
  const onMove = (moveEvent: Readonly<PointerOrigin>): void => {
    const dxPct = ((moveEvent.clientX - args.origin.clientX) / args.rect.width) * 100;
    const dyPct = ((moveEvent.clientY - args.origin.clientY) / args.rect.height) * 100;
    latest = args.kind === "drag"
      ? { ...args.base, x: Math.round(clamp(args.base.x + dxPct, 0, max.x) * 10) / 10, y: Math.round(clamp(args.base.y + dyPct, 0, max.y) * 10) / 10 }
      : { ...args.base, width: Math.round(clamp(args.base.width + dxPct, 14, 65) * 10) / 10 };
    args.onDraft(latest);
  };
  const onUp = (): void => { stop(); args.onCommit(latest); };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onUp);
  return stop;
}

export function OverlayModeBanners(props: {
  readonly config: OverlayConfig;
  readonly mode: OverlayInteractionMode;
  readonly aram: boolean;
  readonly onAramChange: (aram: boolean) => void;
  readonly onUpdateOverlayConfig: (next: OverlayConfig) => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  return (
    <>
      <Show when={props.mode === "edit"}>
        <div class="scio-surface pointer-events-auto mb-2 flex w-fit flex-wrap items-center gap-3 rounded-box px-3 py-2">
          <span class="scio-label">Disposition</span>
          <ModeSwitch aram={props.aram} onChange={props.onAramChange} />
          <button type="button" class="inline-flex h-7 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content" onClick={() => { props.onUpdateOverlayConfig({ ...props.config, widgets: DEFAULT_WIDGET_LAYOUTS }); }}>
            <Icon name="reroll" size={14} />
            Positions par défaut
          </button>
          <button type="button" class="btn btn-sm btn-primary" onClick={() => { props.onSetMode("locked"); }}>
            Terminer (Échap)
          </button>
        </div>
      </Show>
      <Show when={props.mode === "interactive"}>
        <div class="scio-surface pointer-events-auto mb-2 flex w-fit items-center gap-3 rounded-box px-3 py-1 text-xs">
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

export function resolveWidgetLayout(
  drafts: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  saved: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  widget: OverlayWidget,
): WidgetLayout {
  return drafts[widget] ?? saved[widget] ?? DEFAULT_WIDGET_LAYOUTS[widget];
}

export function PositionedWidgetFrame(props: {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly editing: boolean;
  readonly freePositioned: boolean;
  readonly quiet: boolean;
  readonly highlighted: boolean;
  readonly focus: FocusCue | null;
  readonly onStartDrag: (origin: PointerOrigin) => void;
  readonly onStartResize: (origin: PointerOrigin) => void;
  readonly onOpacityChange: (opacity: number) => void;
  readonly renderBody: () => JSX.Element;
}): JSX.Element {
  const [size, setSize] = createSignal<FrameSize | null>(null);
  let frame: HTMLDivElement | undefined;
  onMount(() => {
    if (frame !== undefined) { onCleanup(observeFrame(() => frame, (next) => { setSize(next); })); }
  });
  const cue = (): FocusCue | null => (props.editing || props.focus?.textKey === SKILL_UP_CUE ? null : props.focus);
  const header = (): FocusCue | null => {
    const shown = cue();
    return shown !== null && CUES_WITH_HEADER.has(shown.textKey) ? shown : null;
  };
  const fill = (): JSX.CSSProperties => ({ "--scio-fill": `calc(var(--scio-canvas-fill, 1) * ${String(props.layout.opacity)})` });
  const frameStyle = (): JSX.CSSProperties => {
    if (!props.freePositioned) { return fill(); }
    const placed = clampToFrame(props.layout, size());
    return { position: "absolute", left: `${String(placed.x)}%`, top: `${String(placed.y)}%`, width: `${String(props.layout.width)}%`, ...fill() };
  };
  return (
    <div
      ref={(el) => { frame = el; }}
      style={frameStyle()}
      data-widget={props.widget}
      data-quiet={props.quiet ? "" : undefined}
      class="relative"
      classList={{ "min-w-62": props.widget === "items", "rounded-box ring-1 ring-primary/60 p-1": props.editing, "sm:col-span-2": !props.freePositioned && props.widget === "mayhem" }}
    >
      <Show when={props.editing}>
        <div class="mb-1 flex flex-wrap items-center justify-between gap-x-2 gap-y-0.5 rounded border border-primary/40 bg-primary/20 px-2 py-1 text-[11px]">
          <span
            class="cursor-move select-none font-semibold text-primary"
            onPointerDown={(event) => { event.preventDefault(); props.onStartDrag({ clientX: event.clientX, clientY: event.clientY }); }}
          >
            <Icon name="move" size={12} class="mr-1 inline" />
            {formatWidgetLabel(props.widget)}
          </span>
          <label class="flex items-center gap-1.5 tabular-nums">
            <span>{formatPercent(props.layout.opacity)}</span>
            <input type="range" min="0.35" max="1" step="0.01" value={props.layout.opacity} class="range range-xs range-primary w-16" onInput={(event) => { props.onOpacityChange(Number(event.currentTarget.value)); }} />
          </label>
        </div>
      </Show>
      <div
        class={focusFrameClass(props.widget, props.editing)}
        data-accent={props.editing ? undefined : focusAccent(cue(), props.highlighted)}
      >
        <Show when={header()}>{(shown) => <WidgetFocusHeader widget={props.widget} cue={shown()} />}</Show>
        {props.renderBody()}
      </div>
      <Show when={props.editing && props.freePositioned}>
        <button
          type="button"
          aria-label="Redimensionner"
          class="absolute -right-1 bottom-1 h-6 w-2.5 cursor-ew-resize rounded bg-primary/80"
          onPointerDown={(event) => { event.preventDefault(); props.onStartResize({ clientX: event.clientX, clientY: event.clientY }); }}
        />
      </Show>
    </div>
  );
}

export function OpeningNoteSlot(props: { readonly game: InGameState; readonly decision: MatchDecision | null }): JSX.Element {
  return <OpeningMatchupNote game={props.game} decision={props.decision} class="pointer-events-none absolute top-2 left-1/2 z-10 w-max max-w-[80%] -translate-x-1/2" />;
}
