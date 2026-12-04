import type { JSX } from "solid-js";

import type { TierLetter } from "../explorer/ipc-explorer";

const SHIELD = "M20 2 L37 7 V21 C37 32.5 29.5 40.2 20 44 C10.5 40.2 3 32.5 3 21 V7 Z";
const INK_0 = "var(--color-base-100)";
const INK_1 = "var(--color-panel)";

const TIER_STROKE: Readonly<Record<TierLetter, string>> = {
  S: "var(--color-signal)",
  A: "var(--color-signal)",
  B: "var(--color-base-content)",
  C: "var(--color-warning)",
  D: "var(--color-error)",
};

export function TierBadge(props: { readonly tier: TierLetter; readonly size: number }): JSX.Element {
  const filled = (): boolean => props.tier === "S";
  const color = (): string => TIER_STROKE[props.tier];
  return (
    <svg
      class="shrink-0"
      width={props.size}
      height={Math.round(props.size * 1.15)}
      viewBox="0 0 40 46"
      role="img"
      aria-label={`Tier ${props.tier}`}
    >
      <path d={SHIELD} fill={filled() ? color() : INK_1} />
      <path
        d={SHIELD}
        fill="none"
        stroke={color()}
        stroke-opacity={filled() ? 1 : 0.75}
        stroke-width="1.2"
        vector-effect="non-scaling-stroke"
      />
      <text
        x="20"
        y="28"
        text-anchor="middle"
        font-family="Sporting Grotesque"
        font-weight="700"
        font-size="18"
        fill={filled() ? INK_0 : color()}
      >
        {props.tier}
      </text>
    </svg>
  );
}
