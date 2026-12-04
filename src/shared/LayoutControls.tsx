import type { JSX } from "solid-js";

import { SegmentedControl, type Segment } from "./SegmentedControl";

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
