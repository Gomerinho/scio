import { createMemo, createResource, createSignal, type Accessor } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { fetchOverlayPreview } from "../shared/ipc";
import type { InGameState, MatchDecision, OverlayWidget, WidgetLayout } from "../shared/types";
import { DIMMED_FACTOR, isWidgetDimmed } from "./adaptive-hud";
import { type Box, clampToFrame, coveredZones, type FrameSize, type HudZone, STUDIO_WIDGETS } from "./frame-bounds";
import type { StudioLayout } from "./studio-layout";
export type { StudioLayout };
import { isWidgetVisible } from "./WidgetContent";

export type StudioMode = "normal" | "interactive" | "combat";

export interface StudioPreview {
  readonly game: Accessor<InGameState | null>;
  readonly decision: Accessor<MatchDecision | null>;
  readonly mode: Accessor<StudioMode>;
  readonly setMode: (mode: StudioMode) => void;
  readonly list: Accessor<readonly OverlayWidget[]>;
  readonly shown: Accessor<readonly OverlayWidget[]>;
  readonly placed: (widget: OverlayWidget) => WidgetLayout;
  readonly setSize: (widget: OverlayWidget, size: FrameSize) => void;
  readonly setBox: (widget: OverlayWidget, box: Box) => void;
  readonly collision: (selected: OverlayWidget | null) => string;
  readonly hits: Accessor<ReadonlySet<string>>;
  readonly opacityFor: (widget: OverlayWidget) => number;
  readonly fillFor: (widget: OverlayWidget) => number;
  readonly note: Accessor<string>;
}

function joinNames(names: readonly string[]): string {
  return names.length < 2 ? (names[0] ?? "") : `${names.slice(0, -1).join(", ")} ${t("et")} ${names.at(-1) ?? ""}`;
}

function modeNote(layout: StudioLayout, mode: StudioMode, names: readonly string[]): string {
  if (mode === "interactive") {
    return t("Tout est déplié, comme avec {key}. Repasse en Normal pour déplacer.").replace("{key}", layout.app().hotkeys.interactiveUnlock);
  }
  if (mode === "normal") {
    return "";
  }
  if (!layout.view().adaptiveHud) {
    return t("« Estomper en combat » est coupé.");
  }
  return names.length === 0 ? "" : t("En combat, {names} passent à 50 %.").replace("{names}", joinNames(names));
}

function collisionText(widget: OverlayWidget, zones: readonly HudZone[]): string {
  return t("« {widget} » cache {zones} : déplace-le.")
    .replace("{widget}", formatWidgetLabel(widget))
    .replace("{zones}", joinNames(zones.map((zone) => t(zone.object))));
}

export function createStudioPreview(layout: StudioLayout): StudioPreview {
  const [mode, setMode] = createSignal<StudioMode>("normal");
  const [sizes, setSizes] = createSignal<Partial<Record<OverlayWidget, FrameSize>>>({});
  const [boxes, setBoxes] = createSignal<Partial<Record<OverlayWidget, Box>>>({});
  const [data] = createResource(() => (layout.aram() ? "aram" : "rift"), (source) => fetchOverlayPreview(source === "aram"));
  const loaded = (): ReturnType<typeof data> => (data.state === "ready" || data.state === "refreshing" ? data.latest : undefined);
  const game = (): InGameState | null => loaded()?.state ?? null;
  const decision = (): MatchDecision | null => loaded()?.decision ?? null;
  const list = (): readonly OverlayWidget[] => STUDIO_WIDGETS[layout.aram() ? "aram" : "rift"];
  const shown = (): readonly OverlayWidget[] =>
    list().filter((widget) => layout.enabled(widget) && isWidgetVisible(layout.view(), game(), widget, true));
  const placed = (widget: OverlayWidget): WidgetLayout => clampToFrame(layout.layoutFor(widget), sizes()[widget] ?? null);
  const warningsFor = (widget: OverlayWidget): readonly HudZone[] => {
    const box = boxes()[widget];
    if (box === undefined || game() === null || !shown().includes(widget)) {
      return [];
    }
    const at = placed(widget);
    return coveredZones({ x: at.x * 12.8 + box.x, y: at.y * 7.2 + box.y, w: box.w, h: box.h });
  };
  const dimmed = (widget: OverlayWidget): boolean => {
    const state = game();
    return mode() === "combat" && state !== null && isWidgetDimmed(widget, { ...state, inCombat: true }, { decision: decision(), config: layout.view() }, false);
  };

  const hits = createMemo<ReadonlySet<string>>(() => new Set(shown().flatMap((widget) => warningsFor(widget).map((zone) => zone.id))));
  const collision = (selected: OverlayWidget | null): string => {
    const covering = shown().filter((widget) => warningsFor(widget).length > 0);
    const widget = covering.find((entry) => entry === selected) ?? covering[0];
    return widget === undefined ? "" : collisionText(widget, warningsFor(widget));
  };
  const unavailable = (): boolean => data.state === "errored" || (data.state === "ready" && data.latest === null);
  const note = (): string => {
    if (unavailable()) { return t("L'aperçu ne charge pas. Les positions restent réglables."); }
    const names = shown().filter((widget) => dimmed(widget)).map((widget) => formatWidgetLabel(widget));
    return modeNote(layout, mode(), names);
  };

  return {
    game,
    decision,
    mode,
    setMode: (next) => { setMode(next); },
    list,
    shown,
    placed,
    setSize: (widget, size) => { setSizes((prev) => ({ ...prev, [widget]: size })); },
    setBox: (widget, box) => { setBoxes((prev) => ({ ...prev, [widget]: box })); },
    collision,
    hits,
    opacityFor: (widget) => (dimmed(widget) ? DIMMED_FACTOR : 1),
    fillFor: (widget) => layout.view().opacity * layout.layoutFor(widget).opacity,
    note,
  };
}
