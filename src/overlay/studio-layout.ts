import { createSignal, onCleanup, type Accessor } from "solid-js";

import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import { configForMode, withGlobalOpacity, withModeLayout } from "../shared/overlay-layout";
import type { ScioStore } from "../shared/store";
import type { AppConfig, OverlayConfig, OverlayWidget, WidgetLayout } from "../shared/types";
import { clampToFrame, type DragRequest } from "./frame-bounds";
import { startPointerTransform } from "./OverlayLayoutChrome";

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
  readonly resetAll: () => void;
  readonly resetWidget: (widget: OverlayWidget) => void;
  readonly drag: (req: DragRequest) => void;
  readonly draftOpacity: (opacity: number) => void;
  readonly commitOpacity: (opacity: number) => void;
}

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
  const [opacityDraft, setOpacityDraft] = createSignal<number | null>(null);
  const app = (): AppConfig => props.store.config();
  const view = (): OverlayConfig => ({ ...configForMode(app().overlay, aram()), opacity: opacityDraft() ?? app().overlay.opacity });
  const layoutFor = (widget: OverlayWidget): WidgetLayout => drafts()[widget] ?? view().widgets[widget];
  const cancel = (widget: OverlayWidget): void => { setDrafts((prev) => withoutKey(prev, widget)); };
  const draftLayout = (widget: OverlayWidget, layout: WidgetLayout): void => { setDrafts((prev) => ({ ...prev, [widget]: layout })); };
  const saveLayouts = (widgets: OverlayConfig["widgets"], enabledWidgets = view().enabledWidgets): Promise<void> =>
    props.store.updateConfig({ ...app(), overlay: withModeLayout(app().overlay, aram(), { enabledWidgets, widgets }) });
  const commitLayout = (widget: OverlayWidget, layout: WidgetLayout): void => {
    draftLayout(widget, layout);
    void saveLayouts({ ...view().widgets, [widget]: layout }).then(() => { cancel(widget); });
  };

  return {
    app,
    aram,
    setAram: (next) => { setAram(next); },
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
    resetAll: () => { setDrafts({}); void saveLayouts(DEFAULT_WIDGET_LAYOUTS); },
    resetWidget: (widget) => { commitLayout(widget, { ...DEFAULT_WIDGET_LAYOUTS[widget], opacity: layoutFor(widget).opacity }); },
    drag: createDrag(layoutFor, draftLayout, commitLayout, cancel),
    draftOpacity: (opacity) => { setOpacityDraft(opacity); },
    commitOpacity: (opacity) => {
      void props.store.updateConfig({ ...app(), overlay: withGlobalOpacity(app().overlay, opacity) }).then(() => { setOpacityDraft(null); });
    },
  };
}
