import { createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatGoldSigned, formatMinuteSecond } from "../shared/format";
import { t } from "../shared/i18n";
import { tipOn } from "../shared/tip";
import type { CurveMark, DeathMark, GearStory, GoldPoint, MatchDebrief, MatchRecord } from "../shared/types";
import { isAram } from "./DebriefParts";

const HEIGHT = 284;
const LEFT = 52;
const RIGHT = 16;
const TOP = 28;
const BOTTOM = 52;
const EVEN = 3000;
const RANGES = [6000, 12_000, 18_000, 24_000, 36_000] as const;
const RICH_DEATH_GOLD = 1500;
const NEAR_SEC = 30;

interface Plot {
  readonly x: (sec: number) => number;
  readonly y: (diff: number) => number;
  readonly secAt: (x: number) => number;
  readonly range: number;
  readonly right: number;
}

function makePlot(width: number, points: readonly GoldPoint[], end: number): Plot {
  const highest = Math.max(...points.map((point) => Math.abs(point.diff)));
  const range = RANGES.find((candidate) => highest <= candidate) ?? highest;
  const inner = width - LEFT - RIGHT;
  return {
    x: (sec) => LEFT + (Math.min(sec, end) / end) * inner,
    y: (diff) => TOP + ((range - diff) / (2 * range)) * (HEIGHT - TOP - BOTTOM),
    secAt: (x) => Math.round(Math.min(1, Math.max(0, (x - LEFT) / inner)) * end),
    range,
    right: width - RIGHT,
  };
}

function diffAt(points: readonly GoldPoint[], sec: number): number {
  return points.findLast((point) => point.sec <= sec)?.diff ?? 0;
}

function stepPath(plot: Plot, points: readonly GoldPoint[], from: number, to: number): string {
  const steps = points.filter((point) => point.sec > from && point.sec <= to);
  const start = `M${plot.x(from).toFixed(1)},${plot.y(diffAt(points, from)).toFixed(1)}`;
  return `${start}${steps.map((point) => `H${plot.x(point.sec).toFixed(1)}V${plot.y(point.diff).toFixed(1)}`).join("")}H${plot.x(to).toFixed(1)}`;
}

const capitalize = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
const thousands = (gold: number): string => (gold === 0 ? "0" : `${gold > 0 ? "+" : "−"}${String(Math.abs(gold) / 1000)} k`);

function Axes(props: { readonly plot: Plot; readonly end: number }): JSX.Element {
  const levels = (): readonly number[] => [1, 0.5, 0, -0.5, -1].map((part) => part * props.plot.range);
  const minutes = (): readonly number[] => Array.from({ length: Math.floor((props.end - 60) / 600) }, (_, index) => (index + 1) * 10);
  return (
    <>
      <rect x={LEFT} width={props.plot.right - LEFT} y={props.plot.y(EVEN)} height={props.plot.y(-EVEN) - props.plot.y(EVEN)} class="fill-panel" />
      <For each={levels()}>{(level) => <text x={LEFT - 12} y={props.plot.y(level) + 4} text-anchor="end">{thousands(level)}</text>}</For>
      <For each={minutes()}>{(minute) => <text x={props.plot.x(minute * 60)} y={HEIGHT - 4} text-anchor="middle">{minute} min</text>}</For>
      <line x1={LEFT} x2={props.plot.right} y1={props.plot.y(0)} y2={props.plot.y(0)} class="stroke-base-content/30" />
      <text x={LEFT + 12} y={props.plot.y(EVEN) + 16}>{t("Zone d'égalité")}</text>
    </>
  );
}

function Turn(props: { readonly plot: Plot; readonly sec: number; readonly cause: CurveMark | null }): JSX.Element {
  const x = (): number => props.plot.x(props.sec);
  const before = (): boolean => x() > (LEFT + props.plot.right) / 2;
  const label = (): string => `${props.cause === null ? t("La partie bascule") : capitalize(props.cause.label)}, ${formatMinuteSecond(props.sec)}`;
  return (
    <>
      <line x1={x()} x2={x()} y1={TOP - 8} y2={HEIGHT - BOTTOM} class="stroke-base-content" stroke-width="1.5" stroke-dasharray="4 3" />
      <text x={x() + (before() ? -12 : 12)} y={TOP + 4} text-anchor={before() ? "end" : "start"} class="fill-base-content font-semibold">{label()}</text>
    </>
  );
}

function Deaths(props: { readonly plot: Plot; readonly deaths: readonly DeathMark[] }): JSX.Element {
  return (
    <For each={props.deaths}>
      {(death) => (
        <path
          d={`M${String(props.plot.x(death.sec) - 4)},${String(HEIGHT - BOTTOM + 12)}l8,8m0,-8l-8,8`}
          class={death.gold >= RICH_DEATH_GOLD ? "stroke-warning" : "stroke-base-content"} stroke-width="1.8"
        />
      )}
    </For>
  );
}

interface Reading { readonly sec: number; readonly diff: number; readonly notes: readonly string[] }

function readingAt(debrief: MatchDebrief, sec: number): Reading {
  const { gold, deaths } = debrief.record.timeline;
  const near = (at: number): boolean => Math.abs(at - sec) <= NEAR_SEC;
  return {
    sec,
    diff: diffAt(gold, sec),
    notes: [
      ...debrief.marks.filter((mark) => near(mark.sec)).map((mark) => `${mark.label.replace("Teamfight ", `${t("Combat")} `)} ${mark.ally ? t("pour vous") : t("pour eux")}, ${formatMinuteSecond(mark.sec)}`),
      ...deaths.filter((death) => near(death.sec)).map((death) => `${t("Ta mort")}, ${formatMinuteSecond(death.sec)}, ${String(death.gold)} ${t("or en poche")}`),
    ],
  };
}

function Curve(props: { readonly debrief: MatchDebrief; readonly story: GearStory; readonly width: number }): JSX.Element {
  let svg: SVGSVGElement | undefined;
  const [cursor, setCursor] = createSignal(0);
  const [hovering, setHovering] = createSignal(false);
  const record = (): MatchRecord => props.debrief.record;
  const points = (): readonly GoldPoint[] => record().timeline.gold;
  const plot = (): Plot => makePlot(props.width, points(), record().durationSec);
  const turn = (): number | null => props.story.cause?.sec ?? props.story.splitSec;
  const colored = (): number => (props.story.conclusive ? (turn() ?? 0) : record().durationSec);
  const reading = (): Reading => readingAt(props.debrief, cursor());
  const tip = tipOn(() => (
    <>
      <b class="font-semibold">{formatGoldSigned(reading().diff)}</b> {t("d'équipement à")} {formatMinuteSecond(reading().sec)}
      <For each={reading().notes}>{(note) => <span class="block text-base-content/70">{note}</span>}</For>
    </>
  ));
  return (
    <svg
      ref={(el) => { svg = el; }} width={props.width} height={HEIGHT} class="block fill-muted text-xs" role="img"
      aria-label={`${t("Écart d'équipement entre les deux équipes, en or.")} ${props.story.title}. ${props.story.detail}`}
      onPointerMove={(event) => {
        setCursor(plot().secAt(event.clientX - (svg?.getBoundingClientRect().left ?? 0)));
        setHovering(true);
        tip.onPointerMove(event);
      }}
      onPointerLeave={() => { setHovering(false); tip.onPointerLeave(); }}
    >
      <Axes plot={plot()} end={record().durationSec} />
      <g classList={{ "text-info": props.story.ahead, "text-error": !props.story.ahead }}>
        <Show when={props.story.conclusive}>
          <path d={`${stepPath(plot(), points(), colored(), record().durationSec)}V${String(plot().y(0))}H${String(plot().x(colored()))}Z`} class="fill-current/30" />
          <path d={stepPath(plot(), points(), colored(), record().durationSec)} class="fill-none stroke-current" stroke-width="2.5" />
        </Show>
      </g>
      <Show when={colored() > 0}>
        <path d={stepPath(plot(), points(), 0, colored())} class="fill-none stroke-base-content/60" stroke-width="2" />
      </Show>
      <Show when={props.story.conclusive ? turn() : null}>{(sec) => <Turn plot={plot()} sec={sec()} cause={props.story.cause} />}</Show>
      <Deaths plot={plot()} deaths={record().timeline.deaths} />
      <Show when={hovering()}>
        <line x1={plot().x(cursor())} x2={plot().x(cursor())} y1={TOP} y2={HEIGHT - BOTTOM} class="stroke-base-content/50" />
        <circle cx={plot().x(cursor())} cy={plot().y(reading().diff)} r="4.5" class="fill-base-content stroke-base-100" stroke-width="2" />
      </Show>
      <rect width={props.width} height={HEIGHT} fill="transparent" />
    </svg>
  );
}

function deathCaption(deaths: readonly DeathMark[]): string {
  const rich = deaths.filter((death) => death.gold >= RICH_DEATH_GOLD);
  const head = deaths.length === 1 ? t("Ta mort") : `${t("Tes")} ${String(deaths.length)} ${t("morts")}`;
  return rich.length === 0 ? `${head}.` : `${head}, ${t("dont")} ${String(rich.length)} ${t("en orange avec plus de 1 500 or en poche")}.`;
}

export function GearSection(props: { readonly debrief: MatchDebrief; readonly story: GearStory }): JSX.Element {
  const [width, setWidth] = createSignal(0);
  const deaths = (): readonly DeathMark[] => props.debrief.record.timeline.deaths;
  let box: HTMLDivElement | undefined;
  onMount(() => {
    if (box === undefined) { return; }
    const observer = new ResizeObserver(([entry]) => { if (entry !== undefined) { setWidth(Math.floor(entry.contentRect.width)); } });
    observer.observe(box);
    onCleanup(() => { observer.disconnect(); });
  });
  return (
    <section>
      <h2 class="max-w-[30em] text-title text-balance">{props.story.title}</h2>
      <p class="mt-2 text-muted">{t("Écart d'équipement entre les deux équipes.")} {props.story.detail}</p>
      <div ref={(el) => { box = el; }} class="mt-6 h-[284px] w-full">
        <Show when={width() > 0}><Curve debrief={props.debrief} story={props.story} width={width()} /></Show>
      </div>
      <p class="mt-2 text-xs text-muted">
        <Show when={deaths().length > 0}>
          <svg width="9" height="9" class="mr-1 inline-block" aria-hidden="true"><path d="M1 1l7 7m0-7l-7 7" class="stroke-base-content" stroke-width="1.8" /></svg>
          {deathCaption(deaths())}{" "}
        </Show>
        {t("Équipement : valeur des objets portés, sans l'or en poche.")}
        <Show when={!isAram(props.debrief.record)}> {t("Sous 3 000, l'écart désigne la mauvaise équipe une fois sur trois.")}</Show>
      </p>
    </section>
  );
}
