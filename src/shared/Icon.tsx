import { For, type JSX } from "solid-js";

const PATHS = {
  live: [
    "M4.5 12a7.5 7.5 0 1 0 15 0a7.5 7.5 0 1 0-15 0",
    "M9.8 12a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0",
    "M12 1.8v3M12 19.2v3M1.8 12h3M19.2 12h3",
  ],
  champions: ["M12 3.75 19.5 7.5v6.3c0 3.45-3.15 5.7-7.5 6.9-4.35-1.2-7.5-3.45-7.5-6.9V7.5z"],
  rift: ["M3.75 20.25 20.25 3.75M3.75 3.75h6M3.75 3.75v6M20.25 20.25h-6M20.25 20.25v-6"],
  dice: [
    "M7.5 3.9h9a3.6 3.6 0 0 1 3.6 3.6v9a3.6 3.6 0 0 1-3.6 3.6h-9a3.6 3.6 0 0 1-3.6-3.6v-9a3.6 3.6 0 0 1 3.6-3.6z",
    "M7.8 8.7a.9.9 0 1 0 1.8 0a.9.9 0 1 0-1.8 0M14.4 15.3a.9.9 0 1 0 1.8 0a.9.9 0 1 0-1.8 0M11.1 12a.9.9 0 1 0 1.8 0a.9.9 0 1 0-1.8 0",
  ],
  history: ["M3.5 12a8.5 8.5 0 1 0 2.6-6.1L3.5 8.4", "M3.5 3.8v4.6h4.6", "M12 7.5V12l3 2"],
  pool: ["m12 3 9 4.8-9 4.8-9-4.8z", "m3 12.2 9 4.8 9-4.8", "m3 16.6 9 4.8 9-4.8"],
  overlay: [
    "M5 4.5h14a2.5 2.5 0 0 1 2.5 2.5v10a2.5 2.5 0 0 1-2.5 2.5H5a2.5 2.5 0 0 1-2.5-2.5V7A2.5 2.5 0 0 1 5 4.5z",
    "M13.5 11h4a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-4a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z",
  ],
  settings: [
    "M4 6.5h9M17 6.5h3M4 12h3M11 12h9M4 17.5h11M19 17.5h1",
    "M13 6.5a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
    "M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
    "M15 17.5a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  ],
  pointer: ["M5 3.5 19 10l-6.2 2.2L10.5 19z"],
  play: ["M8 5.5v13l10.5-6.5z"],
  move: ["M12 3v18M3 12h18M9 5.5 12 2.5l3 3M9 18.5l3 3 3-3M5.5 9 2.5 12l3 3M18.5 9l3 3-3 3"],
  download: ["M12 4v11M7 10.5l5 5 5-5M5 20h14"],
  check: ["m5 12.5 4.5 4.5L19 7.5"],
  alert: ["M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0", "M12 7.5v5.5", "M12 16.5v.01"],
  close: ["M6 6l12 12M18 6 6 18"],
  chevronDown: ["m6 9.5 6 6 6-6"],
  chevronUp: ["m6 14.5 6-6 6 6"],
  chevronRight: ["m9.5 6 6 6-6 6"],
  swap: ["M4 8h15l-3.5-3.5M20 16H5l3.5 3.5"],
  note: ["M4 20h4.5L19.5 9 15 4.5 4 15.5z", "m13 6.5 4.5 4.5"],
  search: ["M4 10.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0-13 0", "m15.3 15.3 4.7 4.7"],
  plus: ["M12 5v14M5 12h14"],
  reroll: ["M19.5 12a7.5 7.5 0 1 1-2.2-5.3L20 9.2", "M20 4.5v4.7h-4.7"],
} as const;

export type IconName = keyof typeof PATHS;

export function Icon(props: { readonly name: IconName; readonly size?: number; readonly class?: string }): JSX.Element {
  const size = (): number => props.size ?? 18;
  return (
    <svg
      viewBox="0 0 24 24"
      width={size()}
      height={size()}
      stroke-width={size() <= 12 ? 2.2 : 1.8}
      class={`scio-icon ${props.class ?? ""}`}
      aria-hidden="true"
    >
      <For each={PATHS[props.name]}>{(d) => <path d={d} />}</For>
    </svg>
  );
}
