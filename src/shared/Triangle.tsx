import type { JSX } from "solid-js";

export function Triangle(props: { readonly up: boolean; readonly class?: string; readonly label?: string }): JSX.Element {
  return (
    <svg
      viewBox="0 0 8 8" width="8" height="8" class={`inline-block shrink-0 ${props.class ?? ""}`}
      role={props.label === undefined ? "presentation" : "img"} aria-label={props.label}
    >
      <path d={props.up ? "M4 1 7.5 7H.5Z" : "M4 7 .5 1h7Z"} fill="currentColor" />
    </svg>
  );
}
