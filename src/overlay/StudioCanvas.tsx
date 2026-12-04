import { createSignal, For, onCleanup, onMount, Show, type Accessor, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { InGameState, OverlayWidget, WidgetLayout } from "../shared/types";
import { type Box, type DragRequest, type FrameSize, measureFrame, observeContent, observeFrame, type PointerOrigin } from "./frame-bounds";
import type { OverlayViewProps } from "./overlay-view-props";
import { ScaledStage, STAGE_WIDTH } from "./ScaledStage";
import { HUD_ZONES, type HudZone } from "./studio-hud";
import { WidgetContent } from "./WidgetContent";

interface StudioCanvasProps {
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly widgets: readonly OverlayWidget[];
  readonly placed: (widget: OverlayWidget) => WidgetLayout;
  readonly opacityFor: (widget: OverlayWidget) => number;
  readonly expanded: boolean;
  readonly selected: OverlayWidget | null;
  readonly hits: ReadonlySet<string>;
  readonly onSelect: (widget: OverlayWidget | null) => void;
  readonly onSize: (widget: OverlayWidget, size: FrameSize) => void;
  readonly onBox: (widget: OverlayWidget, box: Box) => void;
  readonly onDrag: (req: DragRequest) => void;
}

function zoneStroke(zone: HudZone, hit: boolean): string {
  if (hit) {
    return "currentColor";
  }
  return zone.warning === null ? "rgb(255 255 255 / 0.1)" : "rgb(255 255 255 / 0.13)";
}

function zoneFill(zone: HudZone, hit: boolean): string {
  if (hit) {
    return "rgb(255 181 71 / 0.09)";
  }
  return zone.warning === null ? "none" : "rgb(255 255 255 / 0.025)";
}

function HudZones(props: { readonly hits: ReadonlySet<string>; readonly scale: Accessor<number> }): JSX.Element {
  const fontSize = (): number => Math.round(11 / props.scale());
  return (
    <svg class="pointer-events-none absolute inset-0" viewBox="0 0 1280 720" width="1280" height="720" aria-hidden="true">
      <For each={HUD_ZONES}>
        {(zone) => {
          const hit = (): boolean => props.hits.has(zone.id);
          return (
            <g class={hit() ? "text-warning" : "text-muted"}>
              <rect
                x={zone.x}
                y={zone.y}
                width={zone.w}
                height={zone.h}
                rx="10"
                vector-effect="non-scaling-stroke"
                stroke-width="1.2"
                stroke={zoneStroke(zone, hit())}
                stroke-dasharray={zone.warning === null ? "5 5" : undefined}
                fill={zoneFill(zone, hit())}
              />
              <text
                x={zone.x + 12}
                y={zone.y + (zone.h < 40 ? Math.min(zone.h - 6, fontSize() + 2) : fontSize() + 10)}
                font-size={String(fontSize())}
                fill="currentColor"
                class="font-semibold uppercase tracking-[0.06em]"
                classList={{ "opacity-60": !hit() }}
              >
                {t(zone.label)}
                {hit() ? t(zone.hidden) : ""}
              </text>
            </g>
          );
        }}
      </For>
    </svg>
  );
}

function Selection(props: {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly box: Box;
  readonly unit: (px: number) => string;
}): JSX.Element {
  const nearRight = (): boolean => (props.layout.x / 100) * STAGE_WIDTH + props.box.x + props.box.w > STAGE_WIDTH - 100;
  return (
    <div
      class="pointer-events-none absolute"
      style={{
        left: `${String(props.box.x)}px`,
        top: `${String(props.box.y)}px`,
        width: `${String(props.box.w)}px`,
        height: `${String(props.box.h)}px`,
        "border-radius": props.unit(8),
        outline: `${props.unit(1.5)} solid rgb(255 255 255 / 0.85)`,
        "outline-offset": props.unit(3),
      }}
    >
      <span
        class="absolute bg-base-content font-bold whitespace-nowrap text-base-100"
        style={{
          left: nearRight() ? undefined : props.unit(-3),
          right: nearRight() ? props.unit(-3) : undefined,
          top: props.layout.y < 4 ? undefined : props.unit(-25),
          bottom: props.layout.y < 4 ? props.unit(-25) : undefined,
          height: props.unit(19),
          "line-height": props.unit(19),
          padding: `0 ${props.unit(7)}`,
          "border-radius": props.unit(5),
          "font-size": props.unit(11),
        }}
      >
        {formatWidgetLabel(props.widget)}
      </span>
    </div>
  );
}

function StudioFrame(props: {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly selected: boolean;
  readonly draggable: boolean;
  readonly opacity: number;
  readonly scale: Accessor<number>;
  readonly onSize: (size: FrameSize) => void;
  readonly onBox: (box: Box) => void;
  readonly onGrab: (origin: PointerOrigin, size: FrameSize | null) => void;
  readonly children: () => JSX.Element;
}): JSX.Element {
  let frame: HTMLDivElement | undefined;
  let body: HTMLDivElement | undefined;
  const [box, setBox] = createSignal<Box>({ x: 0, y: 0, w: 0, h: 0 });
  onMount(() => {
    onCleanup(observeFrame(() => frame, (size) => { props.onSize(size); }));
    onCleanup(observeContent(() => body, (next) => { setBox(next); props.onBox(next); }));
  });
  const unit = (px: number): string => `${String(px / props.scale())}px`;

  return (
    <div
      ref={(el) => { frame = el; }}
      data-widget={props.widget}
      class="absolute select-none"
      classList={{ "cursor-grab active:cursor-grabbing": props.draggable, "cursor-pointer": !props.draggable }}
      style={{
        left: `${String(props.layout.x)}%`,
        top: `${String(props.layout.y)}%`,
        width: `${String(props.layout.width)}%`,
      }}
      onPointerDown={(event) => {
        if (event.button === 0) {
          event.preventDefault();
          props.onGrab({ clientX: event.clientX, clientY: event.clientY }, measureFrame(() => frame));
        }
      }}
    >
      <div ref={(el) => { body = el; }} class="pointer-events-none transition-opacity duration-300" style={{ opacity: String(props.opacity) }}>
        {props.children()}
      </div>
      <Show when={props.selected}>
        <Selection widget={props.widget} layout={props.layout} box={box()} unit={unit} />
      </Show>
    </div>
  );
}

export function StudioCanvas(props: StudioCanvasProps): JSX.Element {
  let stage: HTMLDivElement | undefined;
  const grab = (widget: OverlayWidget, origin: PointerOrigin, size: FrameSize | null): void => {
    props.onSelect(widget);
    const rect = stage?.getBoundingClientRect();
    if (!props.expanded && rect !== undefined) {
      props.onDrag({ widget, origin, rect: { width: rect.width, height: rect.height }, size });
    }
  };

  return (
    <ScaledStage>
      {(scale) => (
        <div
          ref={(el) => { stage = el; }}
          class="relative h-full w-full bg-base-100"
          onPointerDown={(event) => {
            if (event.target instanceof Element && event.target.closest("[data-widget]") === null) {
              props.onSelect(null);
            }
          }}
        >
          <HudZones hits={props.hits} scale={scale} />
          <For each={props.widgets}>
            {(widget) => (
              <StudioFrame
                widget={widget}
                layout={props.placed(widget)}
                selected={props.selected === widget}
                draggable={!props.expanded}
                opacity={props.opacityFor(widget)}
                scale={scale}
                onSize={(size) => { props.onSize(widget, size); }}
                onBox={(next) => { props.onBox(widget, next); }}
                onGrab={(origin, size) => { grab(widget, origin, size); }}
              >
                {() => (
                  <WidgetContent
                    widget={widget}
                    game={props.game}
                    viewProps={props.viewProps}
                    interactive={false}
                    badges={false}
                    expanded={props.expanded}
                    onQuickAction={() => {}}
                    onFlashCue={() => {}}
                  />
                )}
              </StudioFrame>
            )}
          </For>
        </div>
      )}
    </ScaledStage>
  );
}
