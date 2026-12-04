import { createEffect, createSignal, onCleanup, Show, type JSX } from "solid-js";

import { configForMode, isAramGame, mergeModeConfig } from "../shared/overlay-layout";
import type { OverlayConfig, OverlayWidget, WidgetLayout } from "../shared/types";
import { OverlayCanvas, type TransformRequest } from "./OverlayCanvas";
import type { OverlayViewProps } from "./overlay-view-props";
import type { ItemAdvisorAiProps } from "./ItemAdvisorWidget";
import { clampToFrame } from "./frame-bounds";
import {
  OpeningNoteSlot,
  OverlayModeBanners,
  resolveWidgetLayout,
  startPointerTransform,
} from "./OverlayLayoutChrome";

export type { ItemAdvisorAiProps };

interface ModeAwareProps extends OverlayViewProps {
  readonly aram: boolean;
  readonly onAramChange: (aram: boolean) => void;
}

function OverlayViewBody(props: ModeAwareProps): JSX.Element {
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
      size: req.size,
      origin: req.origin,
      base: clampToFrame(layoutFor(req.widget), req.size),
      kind: req.kind,
      onDraft: (layout) => { setDraftLayouts((prev) => ({ ...prev, [req.widget]: layout })); },
      onCommit: (layout) => { stopTransform = undefined; commitLayout(req.widget, layout); },
    });
  };

  return (
    <div class="scio-overlay relative flex flex-col">
      <Show when={props.mode !== "edit" && props.state}>
        {(game) => <OpeningNoteSlot game={game()} decision={props.decision} />}
      </Show>
      <div classList={{ "pointer-events-none absolute inset-x-0 bottom-[17%] z-20 flex justify-center": props.isStandaloneWindow }}>
        <OverlayModeBanners
          config={props.config}
          mode={props.mode}
          aram={props.aram}
          onAramChange={props.onAramChange}
          onUpdateOverlayConfig={props.onUpdateOverlayConfig}
          onSetMode={props.onSetMode}
        />
      </div>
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

export function OverlayView(props: OverlayViewProps): JSX.Element {
  const [editAram, setEditAram] = createSignal<boolean | null>(null);
  const aram = (): boolean => (props.mode === "edit" ? editAram() : null) ?? isAramGame(props.state);
  createEffect(() => {
    if (props.mode !== "edit") {
      setEditAram(null);
    }
  });
  return (
    <OverlayViewBody
      {...props}
      config={configForMode(props.config, aram())}
      aram={aram()}
      onAramChange={(next) => { setEditAram(next); }}
      onUpdateOverlayConfig={(next: OverlayConfig) => {
        props.onUpdateOverlayConfig(mergeModeConfig(props.config, aram(), next));
      }}
    />
  );
}
