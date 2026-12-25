import type { JSX } from "solid-js";

export function StudioButton(props: { readonly label: string; readonly class?: string; readonly disabled?: boolean; readonly onClick: () => void }): JSX.Element {
  return (
    <button
      type="button" disabled={props.disabled}
      class={`h-8 shrink-0 rounded-sm border border-frame bg-panel px-3 font-semibold transition-colors enabled:hover:bg-base-300 disabled:text-muted ${props.class ?? ""}`}
      onClick={() => { props.onClick(); }}
    >
      {props.label}
    </button>
  );
}
