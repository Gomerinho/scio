import { createUniqueId, For, Show, type JSX } from "solid-js";

import { formatGameTime, formatGoldShort } from "../shared/format";
import type { CurveMark, GoldPoint } from "../shared/memory-types";

const WIDTH = 1080;
const HEIGHT = 160;
const PAD = 12;

interface Scale {
  readonly x: (sec: number) => number;
  readonly y: (diff: number) => number;
  readonly zero: number;
}

function makeScale(points: readonly GoldPoint[], marks: readonly CurveMark[]): Scale {
  const maxSec = Math.max(1, ...points.map((p) => p.sec), ...marks.map((m) => m.sec));
  const maxAbs = Math.max(1, ...points.map((p) => Math.abs(p.diff)));
  const half = (HEIGHT - PAD * 2) / 2;
  const zero = HEIGHT / 2;
  return {
    x: (sec) => PAD + (Math.max(0, sec) / maxSec) * (WIDTH - PAD * 2),
    y: (diff) => zero - (diff / maxAbs) * half,
    zero,
  };
}

function diffAt(points: readonly GoldPoint[], sec: number): number {
  const next = points.findIndex((p) => p.sec >= sec);
  if (next === -1) {
    return points.at(-1)?.diff ?? 0;
  }
  const after = points[next];
  const before = points[next - 1];
  if (after === undefined || before === undefined || after.sec === sec) {
    return after?.diff ?? 0;
  }
  const ratio = (sec - before.sec) / (after.sec - before.sec);
  return before.diff + (after.diff - before.diff) * ratio;
}

function linePath(points: readonly GoldPoint[], scale: Scale): string {
  return points.map((p, i) => `${i === 0 ? "M" : "L"}${scale.x(p.sec).toFixed(1)},${scale.y(p.diff).toFixed(1)}`).join(" ");
}

function areaPath(points: readonly GoldPoint[], scale: Scale): string {
  const first = points[0];
  const last = points.at(-1);
  if (first === undefined || last === undefined) {
    return "";
  }
  return `${linePath(points, scale)} L${scale.x(last.sec).toFixed(1)},${String(scale.zero)} L${scale.x(first.sec).toFixed(1)},${String(scale.zero)} Z`;
}

function ariaSummary(lead: number, deficit: number): string {
  return `Courbe d'écart d'or entre les deux équipes. Avance max ${formatGoldShort(lead)}, retard max ${formatGoldShort(deficit)}.`;
}

function CurveSvg(props: {
  readonly points: readonly GoldPoint[];
  readonly marks: readonly CurveMark[];
  readonly label: string;
}): JSX.Element {
  const id = createUniqueId();
  const scale = (): Scale => makeScale(props.points, props.marks);

  return (
    <svg viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`} class="w-full" role="img" aria-label={props.label}>
      <defs>
        <clipPath id={`${id}-above`}>
          <rect x="0" y="0" width={WIDTH} height={scale().zero} />
        </clipPath>
        <clipPath id={`${id}-below`}>
          <rect x="0" y={scale().zero} width={WIDTH} height={HEIGHT - scale().zero} />
        </clipPath>
      </defs>
      <line x1={PAD} x2={WIDTH - PAD} y1={scale().zero} y2={scale().zero} class="stroke-base-content/30" stroke-dasharray="4 4" />
      <path d={areaPath(props.points, scale())} class="fill-success/25" clip-path={`url(#${id}-above)`} />
      <path d={areaPath(props.points, scale())} class="fill-error/25" clip-path={`url(#${id}-below)`} />
      <path d={linePath(props.points, scale())} class="fill-none stroke-base-content/70" stroke-width="1.5" />
      <Show when={props.points.length === 1}>
        <circle cx={scale().x(props.points[0]?.sec ?? 0)} cy={scale().y(props.points[0]?.diff ?? 0)} r="3" class="fill-base-content/70" />
      </Show>
      <For each={props.marks}>
        {(mark) => (
          <circle
            cx={scale().x(mark.sec)}
            cy={scale().y(diffAt(props.points, mark.sec))}
            r="4"
            class={mark.ally ? "fill-success stroke-base-100" : "fill-error stroke-base-100"}
          >
            <title>{`${formatGameTime(mark.sec)} ${mark.label}`}</title>
          </circle>
        )}
      </For>
    </svg>
  );
}

export function GoldCurve(props: {
  readonly points: readonly GoldPoint[];
  readonly marks: readonly CurveMark[];
}): JSX.Element {
  const lead = (): number => Math.max(0, ...props.points.map((p) => p.diff));
  const deficit = (): number => Math.min(0, ...props.points.map((p) => p.diff));

  return (
    <Show when={props.points.length > 0} fallback={<p class="text-sm text-muted">Pas de courbe d&apos;or pour cette partie.</p>}>
      <div class="space-y-2">
        <div class="flex gap-4 text-xs">
          <span class="text-success">Avance max {formatGoldShort(lead())}</span>
          <span class="text-error">Retard max {formatGoldShort(deficit())}</span>
        </div>
        <CurveSvg points={props.points} marks={props.marks} label={ariaSummary(lead(), deficit())} />
        <Show when={props.marks.length > 0}>
          <ul class="flex flex-wrap gap-x-4 gap-y-1 text-xs">
            <For each={props.marks}>
              {(mark) => (
                <li class={mark.ally ? "text-success" : "text-error"}>
                  <span class="tabular-nums">{formatGameTime(mark.sec)}</span> {mark.label}
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </Show>
  );
}
