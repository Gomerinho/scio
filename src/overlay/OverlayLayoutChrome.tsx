import { For, Show, type JSX } from "solid-js";

import type { FocusCue } from "../shared/decision-types";
import { formatPercent, formatWidgetLabel } from "../shared/format";
import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import { ModeSwitch, PresetButtons } from "../shared/LayoutControls";
import { OpeningMatchupNote } from "../shared/MatchupNote";
import { presetLayout, type LayoutPreset } from "../shared/overlay-layout";
import type { InGameState, MatchDecision, OverlayConfig, OverlayInteractionMode, OverlayWidget, WidgetLayout } from "../shared/types";
import { WidgetFocusHeader } from "./FocusHeader";

export const ALL_WIDGETS: readonly OverlayWidget[] = [
  "goldDiff",
  "objectives",
  "items",
  "summoners",
  "mayhem",
];

export interface PointerOrigin {
  readonly clientX: number;
  readonly clientY: number;
}

export interface CanvasSize {
  readonly width: number;
  readonly height: number;
}

export interface TransformArgs {
  readonly rect: CanvasSize;
  readonly origin: PointerOrigin;
  readonly base: WidgetLayout;
  readonly kind: "drag" | "resize";
  readonly onDraft: (layout: WidgetLayout) => void;
  readonly onCommit: (layout: WidgetLayout) => void;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function startPointerTransform(args: TransformArgs): () => void {
  let latest = args.base;
  const stop = (): void => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onUp);
  };
  const onMove = (moveEvent: Readonly<PointerOrigin>): void => {
    const dxPct = ((moveEvent.clientX - args.origin.clientX) / args.rect.width) * 100;
    const dyPct = ((moveEvent.clientY - args.origin.clientY) / args.rect.height) * 100;
    latest =
      args.kind === "drag"
        ? {
            ...args.base,
            x: Math.round(clamp(args.base.x + dxPct, 0, 92) * 10) / 10,
            y: Math.round(clamp(args.base.y + dyPct, 0, 92) * 10) / 10,
          }
        : {
            ...args.base,
            width: Math.round(clamp(args.base.width + dxPct, 14, 65) * 10) / 10,
          };
    args.onDraft(latest);
  };
  const onUp = (): void => {
    stop();
    args.onCommit(latest);
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onUp);
  return stop;
}

function EditToolbar(props: {
  readonly config: OverlayConfig;
  readonly aram: boolean;
  readonly onAramChange: (aram: boolean) => void;
  readonly onPreset: (preset: LayoutPreset) => void;
  readonly onToggleWidget: (widget: OverlayWidget) => void;
  readonly onResetLayouts: () => void;
  readonly onFinish: () => void;
}): JSX.Element {
  return (
    <div class="scio-surface pointer-events-auto mb-2 flex flex-wrap items-center justify-between gap-2 rounded-box px-3 py-2 border border-primary/50">
      <div class="flex flex-wrap items-center gap-1.5">
        <span class="badge badge-primary badge-xs font-semibold">MODE ÉDITION</span>
        <ModeSwitch aram={props.aram} onChange={props.onAramChange} />
        <PresetButtons onPick={props.onPreset} />
        <For each={ALL_WIDGETS}>
          {(widget) => (
            <button
              type="button"
              class="btn btn-xs"
              classList={{
                "btn-secondary": props.config.enabledWidgets.includes(widget),
                "btn-ghost": !props.config.enabledWidgets.includes(widget),
              }}
              onClick={() => {
                props.onToggleWidget(widget);
              }}
            >
              {formatWidgetLabel(widget)}
            </button>
          )}
        </For>
      </div>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          class="btn btn-xs btn-outline"
          onClick={() => {
            props.onResetLayouts();
          }}
        >
          Réinitialiser
        </button>
        <button
          type="button"
          class="btn btn-xs btn-primary"
          onClick={() => {
            props.onFinish();
          }}
        >
          Terminer (Échap)
        </button>
      </div>
    </div>
  );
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
        <EditToolbar
          config={props.config}
          aram={props.aram}
          onAramChange={props.onAramChange}
          onPreset={(preset) => { props.onUpdateOverlayConfig({ ...props.config, ...presetLayout(preset, props.aram) }); }}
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

export function resolveWidgetLayout(
  drafts: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  saved: Readonly<Partial<Record<OverlayWidget, WidgetLayout>>>,
  widget: OverlayWidget,
): WidgetLayout {
  return drafts[widget] ?? saved[widget] ?? DEFAULT_WIDGET_LAYOUTS[widget];
}

function WidgetEditChrome(props: {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly onStartDrag: (origin: PointerOrigin) => void;
  readonly onOpacityChange: (opacity: number) => void;
}): JSX.Element {
  return (
    <div class="mb-1 flex flex-wrap items-center justify-between gap-x-2 gap-y-0.5 rounded bg-primary/20 px-2 py-1 text-[11px] border border-primary/40">
      <span
        class="cursor-move select-none font-semibold text-primary"
        onPointerDown={(event) => {
          event.preventDefault();
          props.onStartDrag({ clientX: event.clientX, clientY: event.clientY });
        }}
      >
        ✥ {formatWidgetLabel(props.widget)}
      </span>
      <label class="flex items-center gap-1.5 tabular-nums">
        <span>{formatPercent(props.layout.opacity)}</span>
        <input
          type="range"
          min="0.35"
          max="1"
          step="0.01"
          value={props.layout.opacity}
          class="range range-xs range-primary w-16"
          onInput={(event) => {
            props.onOpacityChange(Number(event.currentTarget.value));
          }}
        />
      </label>
    </div>
  );
}

const DIMMED_FACTOR = 0.3;

export interface PositionedFrameProps {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly editing: boolean;
  readonly freePositioned: boolean;
  readonly dimmed: boolean;
  readonly highlighted: boolean;
  readonly focus: FocusCue | null;
  readonly onStartDrag: (origin: PointerOrigin) => void;
  readonly onStartResize: (origin: PointerOrigin) => void;
  readonly onOpacityChange: (opacity: number) => void;
  readonly renderBody: () => JSX.Element;
}

export function PositionedWidgetFrame(props: PositionedFrameProps): JSX.Element {
  const frameOpacity = (): string => String(props.dimmed ? props.layout.opacity * DIMMED_FACTOR : props.layout.opacity);
  const focusDanger = (): boolean => props.focus?.priority === "immediateDanger";
  const frameStyle = (): JSX.CSSProperties => {
    if (!props.freePositioned) {
      return { opacity: frameOpacity() };
    }
    return {
      position: "absolute",
      left: `${String(props.layout.x)}%`,
      top: `${String(props.layout.y)}%`,
      width: `${String(props.layout.width)}%`,
      opacity: frameOpacity(),
    };
  };

  return (
    <div
      style={frameStyle()}
      data-widget={props.widget}
      class="relative transition-opacity duration-300"
      classList={{
        "rounded-box ring-1 ring-primary/60 p-1": props.editing,
        "rounded-box ring-2 ring-error/80": !props.editing && props.focus !== null && focusDanger(),
        "rounded-box ring-2 ring-signal/80": !props.editing && props.focus !== null && !focusDanger(),
        "rounded-box ring-2 ring-warning/80": !props.editing && props.focus === null && props.highlighted,
        "sm:col-span-2": !props.freePositioned && props.widget === "mayhem",
      }}
    >
      <Show when={props.editing}>
        <WidgetEditChrome
          widget={props.widget}
          layout={props.layout}
          onStartDrag={props.onStartDrag}
          onOpacityChange={props.onOpacityChange}
        />
      </Show>
      <Show when={props.editing ? null : props.focus}>
        {(cue) => <WidgetFocusHeader widget={props.widget} cue={cue()} />}
      </Show>
      {props.renderBody()}
      <Show when={props.editing && props.freePositioned}>
        <button
          type="button"
          aria-label="Redimensionner"
          class="absolute -right-1 bottom-1 h-6 w-2.5 cursor-ew-resize rounded bg-primary/80"
          onPointerDown={(event) => {
            event.preventDefault();
            props.onStartResize({ clientX: event.clientX, clientY: event.clientY });
          }}
        />
      </Show>
    </div>
  );
}

export function OpeningNoteSlot(props: { readonly game: InGameState; readonly decision: MatchDecision | null }): JSX.Element {
  return (
    <OpeningMatchupNote
      game={props.game}
      decision={props.decision}
      class="pointer-events-none absolute top-2 left-1/2 z-10 w-max max-w-[80%] -translate-x-1/2"
    />
  );
}
