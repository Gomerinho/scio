import { createSignal, For, onCleanup, onMount, Show, type Accessor, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { InGameState, OverlayWidget, WidgetLayout } from "../shared/types";
import { type Box, type DragRequest, type FrameSize, HUD_ZONES, type HudZone, measureFrame, observeContent, observeFrame, type PointerOrigin } from "./frame-bounds";
import { ScaledStage, STAGE_WIDTH } from "./OverlayLayoutChrome";
import { type OverlayViewProps, WidgetContent } from "./WidgetContent";

interface StudioCanvasProps {
  readonly aram: boolean;
  readonly game: InGameState | null;
  readonly viewProps: OverlayViewProps;
  readonly widgets: readonly OverlayWidget[];
  readonly placed: (widget: OverlayWidget) => WidgetLayout;
  readonly opacityFor: (widget: OverlayWidget) => number;
  readonly fillFor: (widget: OverlayWidget) => number;
  readonly expanded: boolean;
  readonly selected: OverlayWidget | null;
  readonly hits: ReadonlySet<string>;
  readonly onSelect: (widget: OverlayWidget | null) => void;
  readonly onSize: (widget: OverlayWidget, size: FrameSize) => void;
  readonly onBox: (widget: OverlayWidget, box: Box) => void;
  readonly onDrag: (req: DragRequest) => void;
}

const GRID = [
  ...Array.from({ length: 15 }, (_, idx) => `M${String((idx + 1) * 80)} 0V720`),
  ...Array.from({ length: 8 }, (_, idx) => `M0 ${String((idx + 1) * 80)}H1280`),
].join("");
const SPELL_SLOTS = Array.from({ length: 6 }, (_, idx) => `M${String(470 + idx * 46)} 664h38v38h-38z`).join("");
const LANES = { rift: "M1092 704V546H1250M1092 704H1250V546M1092 704 1250 546", aram: "M1092 704 1250 546" } as const;

function ScreenGuides(props: { readonly aram: boolean }): JSX.Element {
  return (
    <g fill="none" stroke="white">
      <path d={GRID} stroke-opacity="0.04" />
      <circle cx="640" cy="360" r="16" stroke-opacity="0.3" stroke-width="2" />
      <path d={SPELL_SLOTS} stroke="none" fill="white" fill-opacity="0.08" />
      <path d={LANES[props.aram ? "aram" : "rift"]} stroke-opacity="0.2" stroke-width="6" />
    </g>
  );
}

const beside = (zone: HudZone): boolean => zone.h < 40;

function labelX(zone: HudZone, hit: boolean): number {
  if (beside(zone)) { return zone.x - 10; }
  return hit ? zone.x + zone.w - 12 : zone.x + 12;
}

function HudZones(props: { readonly aram: boolean; readonly hits: ReadonlySet<string>; readonly scale: Accessor<number> }): JSX.Element {
  const fontSize = (): number => Math.round(11 / props.scale());
  return (
    <svg class="pointer-events-none absolute inset-0" viewBox="0 0 1280 720" width="1280" height="720" aria-hidden="true">
      <ScreenGuides aram={props.aram} />
      <For each={HUD_ZONES}>
        {(zone) => {
          const hit = (): boolean => props.hits.has(zone.id);
          return (
            <g class={hit() ? "text-warning" : "text-muted"}>
              <rect
                x={zone.x} y={zone.y} width={zone.w} height={zone.h} rx="10"
                vector-effect="non-scaling-stroke" stroke-width="1.2"
                stroke="currentColor" stroke-opacity={hit() ? 1 : 0.3} fill="currentColor" fill-opacity={hit() ? 0.12 : 0.06}
              />
              <text
                x={labelX(zone, hit())} y={zone.y + fontSize() + (beside(zone) ? 0 : 10)} text-anchor={beside(zone) || hit() ? "end" : "start"}
                font-size={String(fontSize())} fill="currentColor" class="font-semibold"
              >
                {t(zone.label)}{hit() ? t(zone.hidden) : ""}
              </text>
            </g>
          );
        }}
      </For>
    </svg>
  );
}

function tagPlace(layout: WidgetLayout, box: Box, unit: (px: number) => string): JSX.CSSProperties {
  if ((layout.x / 100) * STAGE_WIDTH + box.x + box.w / 2 > STAGE_WIDTH / 2) {
    return { right: `calc(100% + ${unit(7)})`, ...(layout.y < 6 ? { top: "0" } : { top: "50%", transform: "translateY(-50%)" }) };
  }
  return layout.y < 6 ? { left: unit(-3), top: `calc(100% + ${unit(6)})` } : { left: unit(-3), bottom: `calc(100% + ${unit(6)})` };
}

function WidgetTag(props: { readonly widget: OverlayWidget; readonly layout: WidgetLayout; readonly box: Box; readonly selected: boolean; readonly unit: (px: number) => string }): JSX.Element {
  return (
    <div
      class="pointer-events-none absolute"
      style={{
        left: `${String(props.box.x)}px`, top: `${String(props.box.y)}px`, width: `${String(props.box.w)}px`, height: `${String(props.box.h)}px`,
        "border-radius": props.unit(4), outline: props.selected ? `${props.unit(1.5)} solid white` : undefined, "outline-offset": props.unit(3),
      }}
    >
      <span
        class="absolute font-semibold whitespace-nowrap"
        classList={{ "bg-base-content text-base-100": props.selected, "text-base-content": !props.selected }}
        style={{
          ...tagPlace(props.layout, props.box, props.unit), "line-height": props.unit(17), "font-size": props.unit(11),
          padding: `0 ${props.unit(props.selected ? 6 : 3)}`, "border-radius": props.unit(4),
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
  readonly named: boolean;
  readonly draggable: boolean;
  readonly opacity: number;
  readonly fill: number;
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
      style={{ left: `${String(props.layout.x)}%`, top: `${String(props.layout.y)}%`, width: `${String(props.layout.width)}%` }}
      onPointerDown={(event) => {
        if (event.button === 0) {
          event.preventDefault();
          props.onGrab({ clientX: event.clientX, clientY: event.clientY }, measureFrame(() => frame));
        }
      }}
    >
      <div ref={(el) => { body = el; }} class="pointer-events-none transition-opacity duration-300" style={{ opacity: String(props.opacity), "--scio-fill": String(props.fill) }}>
        {props.children()}
      </div>
      <Show when={props.selected || props.named}><WidgetTag widget={props.widget} layout={props.layout} box={box()} selected={props.selected} unit={unit} /></Show>
    </div>
  );
}

function PreviewBody(props: { readonly widget: OverlayWidget; readonly game: InGameState | null; readonly viewProps: OverlayViewProps; readonly expanded: boolean }): JSX.Element {
  return (
    <Show when={props.game} fallback={<div class="h-8 rounded-sm border border-muted" />}>
      <WidgetContent
        widget={props.widget} game={props.game} viewProps={props.viewProps}
        interactive={false} badges={false} expanded={props.expanded} onQuickAction={() => {}} onFlashCue={() => {}}
      />
    </Show>
  );
}

export function WidgetPreview(props: { readonly widget: OverlayWidget; readonly game: InGameState | null; readonly viewProps: OverlayViewProps; readonly fill: number }): JSX.Element {
  return (
    <div class="flex justify-center rounded-sm bg-base-300 p-2" inert>
      <div data-widget={props.widget} class="max-w-full" style={{ "--scio-fill": String(props.fill) }}>
        <PreviewBody widget={props.widget} game={props.game} viewProps={props.viewProps} expanded={false} />
      </div>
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
          class="relative h-full w-full bg-base-300"
          onPointerDown={(event) => {
            if (event.target instanceof Element && event.target.closest("[data-widget]") === null) { props.onSelect(null); }
          }}
        >
          <HudZones aram={props.aram} hits={props.hits} scale={scale} />
          <For each={props.widgets}>
            {(widget) => (
              <StudioFrame
                widget={widget} layout={props.placed(widget)} selected={props.selected === widget} named={!props.expanded} draggable={!props.expanded}
                opacity={props.opacityFor(widget)} fill={props.fillFor(widget)} scale={scale}
                onSize={(size) => { props.onSize(widget, size); }} onBox={(next) => { props.onBox(widget, next); }}
                onGrab={(origin, size) => { grab(widget, origin, size); }}
              >
                {() => <PreviewBody widget={widget} game={props.game} viewProps={props.viewProps} expanded={props.expanded} />}
              </StudioFrame>
            )}
          </For>
        </div>
      )}
    </ScaledStage>
  );
}
