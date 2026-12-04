import { createSignal, type JSX } from "solid-js";

import type { ScioStore } from "../shared/store";
import type { OverlayWidget } from "../shared/types";
import type { OverlayViewProps } from "./overlay-view-props";
import { StudioCanvas } from "./StudioCanvas";
import { HotkeysRow } from "./StudioHotkeys";
import { createStudioLayout } from "./studio-layout";
import { StudioPanel } from "./StudioPanel";
import { StudioHint, StudioToolbar } from "./StudioParts";
import { createStudioPreview } from "./studio-preview";

const noop = (): void => {};

export function OverlayStudio(props: { readonly store: ScioStore }): JSX.Element {
  const layout = createStudioLayout(props);
  const preview = createStudioPreview(layout);
  const [selected, setSelected] = createSignal<OverlayWidget | null>(null);
  const current = (): OverlayWidget | null => {
    const widget = selected();
    return widget !== null && preview.list().includes(widget) ? widget : null;
  };
  const viewProps = (): OverlayViewProps => ({
    state: preview.game(),
    decision: preview.decision(),
    ai: { provider: layout.app().ai.provider, prefsKey: props.store.aiPrefsKey(), envelope: null, loading: false, onRequest: noop },
    config: layout.view(),
    mode: "locked",
    hoveredWidget: null,
    isStandaloneWindow: false,
    onSelectTargetItem: noop,
    onSelectBuildPage: noop,
    onRerollAugments: noop,
    onUpdateOverlayConfig: noop,
    onSetMode: noop,
  });

  return (
    <div class="flex flex-col gap-3">
      <StudioToolbar
        aram={layout.aram()}
        mode={preview.mode()}
        note={preview.note()}
        onAram={layout.setAram}
        onMode={preview.setMode}
        onReset={layout.resetAll}
      />
      <div class="grid grid-cols-[minmax(0,1fr)_256px] items-start gap-4 xl:grid-cols-[minmax(0,1fr)_296px]">
        <div class="flex min-w-0 flex-col gap-3">
          <StudioCanvas
            game={preview.game()}
            viewProps={viewProps()}
            widgets={preview.shown()}
            placed={preview.placed}
            opacityFor={preview.opacityFor}
            expanded={preview.mode() === "interactive"}
            selected={current()}
            hits={preview.hits()}
            onSelect={(widget) => { setSelected(widget); }}
            onSize={preview.setSize}
            onBox={preview.setBox}
            onDrag={layout.drag}
          />
          <StudioHint
            widget={current()}
            layoutFor={preview.placed}
            warningsFor={preview.warningsFor}
            onReset={layout.resetWidget}
          />
          <HotkeysRow hotkeys={layout.app().hotkeys} onChange={(hotkeys) => { layout.saveApp({ ...layout.app(), hotkeys }); }} />
        </div>
        <StudioPanel layout={layout} list={preview.list()} selected={current()} onSelect={(widget) => { setSelected(widget); }} />
      </div>
    </div>
  );
}
