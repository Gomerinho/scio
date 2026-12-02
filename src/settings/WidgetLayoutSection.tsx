import { createSignal, For, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import { ModeSwitch, PresetButtons } from "../shared/LayoutControls";
import { configForMode, presetLayout, withModeLayout } from "../shared/overlay-layout";
import type { AppConfig, ModeLayout, OverlayWidget } from "../shared/types";

const ALL_WIDGETS: readonly OverlayWidget[] = [
  "goldDiff",
  "objectives",
  "items",
  "summoners",
  "mayhem",
];

export function WidgetLayoutSection(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  const [aram, setAram] = createSignal(false);
  const layout = (): ModeLayout => configForMode(props.config.overlay, aram());
  const saveLayout = (next: ModeLayout): void => {
    props.onSave({ ...props.config, overlay: withModeLayout(props.config.overlay, aram(), next) });
  };
  const toggleWidget = (widget: OverlayWidget): void => {
    const current = layout().enabledWidgets;
    saveLayout({
      widgets: layout().widgets,
      enabledWidgets: current.includes(widget)
        ? current.filter((entry) => entry !== widget)
        : [...current, widget],
    });
  };

  return (
    <div class="space-y-1.5">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="text-xs text-base-content/70">Widgets actifs</span>
        <ModeSwitch aram={aram()} onChange={(next) => { setAram(next); }} />
      </div>
      <div class="flex flex-wrap items-center gap-1.5">
        <PresetButtons onPick={(preset) => { saveLayout(presetLayout(preset, aram())); }} />
        <button
          type="button"
          class="btn btn-xs btn-ghost"
          onClick={() => { saveLayout({ enabledWidgets: layout().enabledWidgets, widgets: DEFAULT_WIDGET_LAYOUTS }); }}
        >
          Réinitialiser positions
        </button>
      </div>
      <div class="flex flex-wrap gap-2">
        <For each={ALL_WIDGETS}>
          {(widget) => (
            <label class="label cursor-pointer gap-1.5 rounded bg-base-100 px-2 py-1 border border-base-300">
              <input
                type="checkbox"
                class="checkbox checkbox-xs checkbox-primary"
                checked={layout().enabledWidgets.includes(widget)}
                onChange={() => { toggleWidget(widget); }}
              />
              <span class="text-xs">{formatWidgetLabel(widget)}</span>
            </label>
          )}
        </For>
      </div>
    </div>
  );
}
