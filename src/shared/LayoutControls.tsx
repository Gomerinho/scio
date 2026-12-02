import { For, type JSX } from "solid-js";

import { LAYOUT_PRESETS, type LayoutPreset } from "./overlay-layout";

export function ModeSwitch(props: {
  readonly aram: boolean;
  readonly onChange: (aram: boolean) => void;
}): JSX.Element {
  return (
    <div class="join">
      <button
        type="button"
        class="btn btn-xs join-item"
        classList={{ "btn-primary": !props.aram, "btn-ghost": props.aram }}
        onClick={() => { props.onChange(false); }}
      >
        Faille
      </button>
      <button
        type="button"
        class="btn btn-xs join-item"
        classList={{ "btn-primary": props.aram, "btn-ghost": !props.aram }}
        onClick={() => { props.onChange(true); }}
      >
        ARAM
      </button>
    </div>
  );
}

export function PresetButtons(props: { readonly onPick: (preset: LayoutPreset) => void }): JSX.Element {
  return (
    <For each={LAYOUT_PRESETS}>
      {(preset) => (
        <button type="button" class="btn btn-xs btn-outline" onClick={() => { props.onPick(preset.id); }}>
          {preset.label}
        </button>
      )}
    </For>
  );
}
