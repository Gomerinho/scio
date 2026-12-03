import { For, type JSX } from "solid-js";

import { SegmentedControl, type Segment } from "./SegmentedControl";
import { LAYOUT_PRESETS, type LayoutPreset } from "./overlay-layout";

const MODES: readonly Segment<"rift" | "aram">[] = [{ id: "rift", label: "Faille" }, { id: "aram", label: "ARAM" }];

export function ModeSwitch(props: {
  readonly aram: boolean;
  readonly onChange: (aram: boolean) => void;
}): JSX.Element {
  return (
    <SegmentedControl
      ariaLabel="Mode"
      segments={MODES}
      value={props.aram ? "aram" : "rift"}
      onChange={(mode) => { props.onChange(mode === "aram"); }}
    />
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
