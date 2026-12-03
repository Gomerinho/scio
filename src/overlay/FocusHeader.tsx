import type { JSX } from "solid-js";

import type { FocusCue } from "../shared/decision-types";
import type { OverlayWidget } from "../shared/types";
import { formatFocusCue } from "./adaptive-hud";

export function focusFrameClass(
  widget: OverlayWidget,
  editing: boolean,
  focus: FocusCue | null,
  highlighted: boolean,
): string {
  if (editing) {
    return "w-full";
  }
  const base = widget === "objectives" ? "w-fit max-w-full ml-auto" : "w-fit max-w-full";
  if (focus !== null) {
    const tone = focus.priority === "immediateDanger" ? "ring-error/80" : "ring-signal/80";
    return `${base} rounded-box ring-2 ${tone}`;
  }
  return highlighted ? `${base} rounded-box ring-2 ring-warning/80` : base;
}

export function WidgetFocusHeader(props: { readonly widget: OverlayWidget; readonly cue: FocusCue }): JSX.Element {
  const danger = (): boolean => props.cue.priority === "immediateDanger";
  return (
    <div
      role="status"
      class="scio-surface pointer-events-none mb-1 flex items-center gap-1.5 rounded-box border-l-2 px-2 py-1 text-[11px] font-semibold leading-tight text-base-content tabular-nums"
      classList={{
        "border-l-error": danger(),
        "border-l-signal": !danger(),
        "ml-auto w-fit max-w-full": props.widget === "objectives",
        "w-56": props.widget === "items",
        "w-max max-w-60": props.widget !== "objectives" && props.widget !== "items",
      }}
    >
      <span class="h-1.5 w-1.5 shrink-0 rounded-full" classList={{ "bg-error": danger(), "bg-signal": !danger() }} />
      <span>{formatFocusCue(props.cue)}</span>
    </div>
  );
}
