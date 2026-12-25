import { createSignal, type JSX } from "solid-js";

import type { ScioStore } from "../shared/store";
import type { OverlayWidget } from "../shared/types";
import { StudioCanvas, WidgetPreview } from "./StudioCanvas";
import { HotkeysRow } from "./StudioHotkeys";
import { createStudioLayout } from "./studio-layout";
import { StudioHint } from "./StudioHint";
import { StudioPanel, StudioToolbar } from "./StudioPanel";
import { createStudioPreview } from "./studio-preview";
import type { OverlayViewProps } from "./WidgetContent";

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
    state: preview.game(), decision: preview.decision(),
    ai: { provider: layout.app().ai.provider, prefsKey: props.store.aiPrefsKey(), envelope: null, loading: false, onRequest: noop },
    config: layout.view(), mode: "locked", hoveredWidget: null, isStandaloneWindow: false,
    onSelectTargetItem: noop, onSelectBuildPage: noop, onRerollAugments: noop, onUpdateOverlayConfig: noop, onSetMode: noop,
  });

  return (
    <div class="-mb-8 flex h-[calc(100%+32px)] flex-col gap-3">
      <StudioToolbar
        aram={layout.aram()} mode={preview.mode()} atDefaults={layout.atDefaults()} canUndoReset={layout.canUndoReset()}
        onAram={layout.setAram} onMode={preview.setMode} onReset={layout.resetAll} onUndoReset={layout.undoReset}
      />
      <div class="grid shrink grid-cols-[minmax(0,1fr)_264px] gap-6" classList={{ "min-h-[436px]": current() === "summoners", "min-h-[372px]": current() !== "summoners" }}>
        <div class="flex min-h-0 flex-col gap-2">
          <div class="aspect-video min-h-0 w-full [container-type:size]">
            <div class="w-[min(100cqw,177.78cqh)]">
              <StudioCanvas
                aram={layout.aram()} game={preview.game()} viewProps={viewProps()} widgets={preview.shown()} placed={preview.placed}
                opacityFor={preview.opacityFor} fillFor={preview.fillFor} expanded={preview.mode() === "interactive"} selected={current()}
                hits={preview.hits()} onSelect={(widget) => { setSelected(widget); }} onSize={preview.setSize}
                onBox={preview.setBox} onDrag={layout.drag}
              />
            </div>
          </div>
          <StudioHint
            widget={current()} collision={preview.collision(current())} note={preview.note()}
            atDefaults={layout.atDefaults(current() ?? undefined)} onReset={layout.resetWidget}
          />
        </div>
        <StudioPanel
          layout={layout} list={preview.list()} selected={current()} onSelect={(widget) => { setSelected(widget); }}
          preview={(widget) => <WidgetPreview widget={widget} game={preview.game()} viewProps={viewProps()} fill={preview.fillFor(widget)} />}
        />
      </div>
      <HotkeysRow hotkeys={layout.app().hotkeys} onChange={(hotkeys) => { layout.saveApp({ ...layout.app(), hotkeys }); }} />
    </div>
  );
}
