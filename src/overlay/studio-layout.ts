import { createSignal, onCleanup, type Accessor } from "solid-js";

import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import { configForMode, withGlobalOpacity, withModeLayout } from "../shared/format";
import type { ScioStore } from "../shared/store";
import type { AppConfig, OverlayConfig, OverlayWidget, WidgetLayout } from "../shared/types";
import { clampToFrame, type DragRequest } from "./frame-bounds";
import { ALL_WIDGETS, startPointerTransform } from "./OverlayLayoutChrome";

type Drafts = Partial<Record<OverlayWidget, WidgetLayout>>;

export interface StudioLayout {
  readonly app: Accessor<AppConfig>;
  readonly aram: Accessor<boolean>;
  readonly setAram: (aram: boolean) => void;
  readonly view: Accessor<OverlayConfig>;
  readonly layoutFor: (widget: OverlayWidget) => WidgetLayout;
  readonly enabled: (widget: OverlayWidget) => boolean;
  readonly saveApp: (next: AppConfig) => void;
  readonly draftLayout: (widget: OverlayWidget, layout: WidgetLayout) => void;
  readonly commitLayout: (widget: OverlayWidget, layout: WidgetLayout) => void;
  readonly toggle: (widget: OverlayWidget, on: boolean) => void;
  readonly atDefaults: (widget?: OverlayWidget) => boolean;
  readonly resetAll: () => void;
  readonly canUndoReset: Accessor<boolean>;
  readonly undoReset: () => void;
  readonly resetWidget: (widget: OverlayWidget) => void;
  readonly drag: (req: DragRequest) => void;
  readonly draftOpacity: (opacity: number) => void;
  readonly commitOpacity: (opacity: number) => void;
}

type Layouts = OverlayConfig["widgets"];

const isDefaultPlace = (widget: OverlayWidget, layout: WidgetLayout): boolean => {
  const home = DEFAULT_WIDGET_LAYOUTS[widget];
  return layout.x === home.x && layout.y === home.y && layout.width === home.width;
};

const defaultPlace = (widget: OverlayWidget, layouts: Layouts): WidgetLayout => ({ ...DEFAULT_WIDGET_LAYOUTS[widget], opacity: layouts[widget].opacity });

const defaultPlaces = (layouts: Layouts): Layouts => ({
  goldDiff: defaultPlace("goldDiff", layouts),
  objectives: defaultPlace("objectives", layouts),
  items: defaultPlace("items", layouts),
  summoners: defaultPlace("summoners", layouts),
  mayhem: defaultPlace("mayhem", layouts),
});

function withoutKey(drafts: Drafts, widget: OverlayWidget): Drafts {
  const copy = { ...drafts };
  delete copy[widget];
  return copy;
}

function createDrag(layoutFor: (widget: OverlayWidget) => WidgetLayout, draft: StudioLayout["draftLayout"], commit: StudioLayout["commitLayout"], cancel: (widget: OverlayWidget) => void): (req: DragRequest) => void {
  let stop: (() => void) | undefined;
  onCleanup(() => { stop?.(); });
  return (req) => {
    stop?.();
    const base = clampToFrame(layoutFor(req.widget), req.size);
    stop = startPointerTransform({
      rect: req.rect,
      size: req.size,
      origin: req.origin,
      base,
      kind: "drag",
      onDraft: (layout) => { draft(req.widget, layout); },
      onCommit: (layout) => {
        stop = undefined;
        if (layout.x === base.x && layout.y === base.y) {
          cancel(req.widget);
        } else {
          commit(req.widget, layout);
        }
      },
    });
  };
}

export function createStudioLayout(props: { readonly store: ScioStore }): StudioLayout {
  const [aram, setAram] = createSignal(false);
  const [drafts, setDrafts] = createSignal<Drafts>({});
  const [beforeReset, setBeforeReset] = createSignal<Layouts | null>(null);
  const [opacityDraft, setOpacityDraft] = createSignal<number | null>(null);
  const app = (): AppConfig => props.store.config();
  const view = (): OverlayConfig => ({ ...configForMode(app().overlay, aram()), opacity: opacityDraft() ?? app().overlay.opacity });
  const layoutFor = (widget: OverlayWidget): WidgetLayout => drafts()[widget] ?? view().widgets[widget];
  const cancel = (widget: OverlayWidget): void => { setDrafts((prev) => withoutKey(prev, widget)); };
  const draftLayout = (widget: OverlayWidget, layout: WidgetLayout): void => { setDrafts((prev) => ({ ...prev, [widget]: layout })); };
  const saveLayouts = (widgets: Layouts, enabledWidgets = view().enabledWidgets): Promise<void> =>
    props.store.updateConfig({ ...app(), overlay: withModeLayout(app().overlay, aram(), { enabledWidgets, widgets }) });
  const commitLayout = (widget: OverlayWidget, layout: WidgetLayout): void => {
    setBeforeReset(null);
    draftLayout(widget, layout);
    void saveLayouts({ ...view().widgets, [widget]: layout }).then(() => { cancel(widget); });
  };

  return {
    app,
    aram,
    setAram: (next) => { setBeforeReset(null); setAram(next); },
    view,
    layoutFor,
    enabled: (widget) => view().enabledWidgets.includes(widget),
    saveApp: (next) => { void props.store.updateConfig(next); },
    draftLayout,
    commitLayout,
    toggle: (widget, on) => {
      const rest = view().enabledWidgets.filter((entry) => entry !== widget);
      void saveLayouts(view().widgets, on ? [...rest, widget] : rest);
    },
    atDefaults: (widget) => (widget === undefined ? ALL_WIDGETS : [widget]).every((entry) => isDefaultPlace(entry, layoutFor(entry))),
    resetAll: () => {
      const before = view().widgets;
      setDrafts({});
      setBeforeReset(before);
      void saveLayouts(defaultPlaces(before));
    },
    canUndoReset: () => beforeReset() !== null,
    undoReset: () => {
      const before = beforeReset();
      setBeforeReset(null);
      if (before !== null) { void saveLayouts(before); }
    },
    resetWidget: (widget) => { commitLayout(widget, defaultPlace(widget, view().widgets)); },
    drag: createDrag(layoutFor, draftLayout, commitLayout, cancel),
    draftOpacity: (opacity) => { setOpacityDraft(opacity); },
    commitOpacity: (opacity) => {
      setBeforeReset(null);
      void props.store.updateConfig({ ...app(), overlay: withGlobalOpacity(app().overlay, opacity) }).then(() => { setOpacityDraft(null); });
    },
  };
}
