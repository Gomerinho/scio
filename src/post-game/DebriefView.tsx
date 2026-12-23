import { createSignal, createUniqueId, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatGameTime, formatGoldShort } from "../shared/format";
import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { Memory } from "../shared/memory";
import type { AiProvider, CurveMark, DeathMark, EloBracket, GoldPoint, MatchDebrief, MatchRecord } from "../shared/types";
import { DebriefPoster, FindingCard, LessonBlock, PurchasesBlock } from "./DebriefParts";
import { LevelEmblems } from "./LevelEmblems";
import { Scoreboard } from "./Scoreboard";

const SECTION = "border-t border-line py-[18px]";
const HEIGHT = 168;
const PAD_LEFT = 36;
const PAD_RIGHT = 10;
const PAD_TOP = 28;
const PAD_BOTTOM = 22;
const RICH_DEATH_GOLD = 1500;
const LABEL_GAP = 70;

interface Scale {
  readonly x: (sec: number) => number;
  readonly y: (diff: number) => number;
  readonly zero: number;
  readonly top: number;
}

function makeScale(width: number, points: readonly GoldPoint[], maxSec: number): Scale {
  const top = Math.ceil(Math.max(1000, ...points.map((p) => Math.abs(p.diff))) / 1000) * 1000;
  const inner = HEIGHT - PAD_TOP - PAD_BOTTOM;
  const zero = PAD_TOP + inner / 2;
  return { x: (sec) => PAD_LEFT + (Math.max(0, sec) / maxSec) * (width - PAD_LEFT - PAD_RIGHT), y: (diff) => zero - (diff / top) * (inner / 2), zero, top };
}

function diffAt(points: readonly GoldPoint[], sec: number): number {
  const next = points.findIndex((p) => p.sec >= sec);
  if (next === -1) { return points.at(-1)?.diff ?? 0; }
  const after = points[next];
  const before = points[next - 1];
  if (after === undefined || before === undefined || after.sec === sec) { return after?.diff ?? 0; }
  return before.diff + (after.diff - before.diff) * ((sec - before.sec) / (after.sec - before.sec));
}

const linePath = (points: readonly GoldPoint[], scale: Scale): string =>
  points.map((p, i) => `${i === 0 ? "M" : "L"}${scale.x(p.sec).toFixed(1)},${scale.y(p.diff).toFixed(1)}`).join(" ");

function areaPath(points: readonly GoldPoint[], scale: Scale): string {
  const first = points[0];
  const last = points.at(-1);
  if (first === undefined || last === undefined) { return ""; }
  return `${linePath(points, scale)} L${scale.x(last.sec).toFixed(1)},${String(scale.zero)} L${scale.x(first.sec).toFixed(1)},${String(scale.zero)} Z`;
}

const shortLabel = (label: string): string =>
  label.replace("Teamfight ", "TF ").replace("Dragon ", "Drag. ").replace("Larves du Néant", "Larves").replace("Baron Nashor", "Baron");

function labelRows(marks: readonly CurveMark[], scale: Scale): readonly number[] {
  let lastX = -LABEL_GAP;
  let row = 0;
  return marks.map((mark) => {
    const x = scale.x(mark.sec);
    row = x - lastX < LABEL_GAP ? 1 - row : 0;
    lastX = x;
    return row;
  });
}

function CurveSvg(props: {
  readonly width: number;
  readonly points: readonly GoldPoint[];
  readonly marks: readonly CurveMark[];
  readonly deaths: readonly DeathMark[];
  readonly label: string;
}): JSX.Element {
  const id = createUniqueId();
  const maxSec = (): number => Math.max(1, ...props.points.map((p) => p.sec), ...props.marks.map((m) => m.sec), ...props.deaths.map((d) => d.sec));
  const scale = (): Scale => makeScale(props.width, props.points, maxSec());
  const rows = (): readonly number[] => labelRows(props.marks, scale());
  const ticks = (): readonly number[] => Array.from({ length: Math.floor((maxSec() - 1) / 300) }, (_, i) => (i + 1) * 300);
  const axis = "fill-muted text-[10.5px]";

  return (
    <svg width={props.width} height={HEIGHT} viewBox={`0 0 ${String(props.width)} ${String(HEIGHT)}`} class="block overflow-visible" role="img" aria-label={props.label}>
      <defs>
        <clipPath id={`${id}-above`}><rect x="0" y="0" width={props.width} height={scale().zero} /></clipPath>
        <clipPath id={`${id}-below`}><rect x="0" y={scale().zero} width={props.width} height={HEIGHT - scale().zero} /></clipPath>
        <linearGradient id={`${id}-up`} x1="0" y1={PAD_TOP} x2="0" y2={scale().zero} gradientUnits="userSpaceOnUse">
          <stop offset="0" class="[stop-color:var(--color-info)]" stop-opacity="0.42" />
          <stop offset="1" class="[stop-color:var(--color-info)]" stop-opacity="0.02" />
        </linearGradient>
        <linearGradient id={`${id}-down`} x1="0" y1={scale().zero} x2="0" y2={HEIGHT - PAD_BOTTOM} gradientUnits="userSpaceOnUse">
          <stop offset="0" class="[stop-color:var(--color-error)]" stop-opacity="0.02" />
          <stop offset="1" class="[stop-color:var(--color-error)]" stop-opacity="0.4" />
        </linearGradient>
      </defs>
      <For each={ticks()}>
        {(sec) => (
          <>
            <line x1={scale().x(sec)} x2={scale().x(sec)} y1={PAD_TOP} y2={HEIGHT - PAD_BOTTOM} class="stroke-base-content/5" />
            <text x={scale().x(sec)} y={HEIGHT - 5} text-anchor="middle" class={axis}>{sec / 60}</text>
          </>
        )}
      </For>
      <text x={PAD_LEFT - 8} y={PAD_TOP + 4} text-anchor="end" class={axis}>{`+${String(scale().top / 1000)} k`}</text>
      <text x={PAD_LEFT - 8} y={scale().zero + 4} text-anchor="end" class={axis}>0</text>
      <text x={PAD_LEFT - 8} y={HEIGHT - PAD_BOTTOM + 2} text-anchor="end" class={axis}>{`−${String(scale().top / 1000)} k`}</text>
      <line x1={PAD_LEFT} x2={props.width - PAD_RIGHT} y1={scale().zero} y2={scale().zero} class="stroke-base-content/20" stroke-dasharray="3 4" />
      <path d={areaPath(props.points, scale())} fill={`url(#${id}-up)`} clip-path={`url(#${id}-above)`} />
      <path d={areaPath(props.points, scale())} fill={`url(#${id}-down)`} clip-path={`url(#${id}-below)`} />
      <path d={linePath(props.points, scale())} class="fill-none stroke-base-content" stroke-width="1.8" stroke-linejoin="round" />
      <For each={props.marks}>
        {(mark, index) => {
          const cx = (): number => scale().x(mark.sec);
          const cy = (): number => scale().y(diffAt(props.points, mark.sec));
          const tip = (): string =>
            mark.ally
              ? `M${String(cx())},${String(cy() - 6)} L${String(cx() + 5.5)},${String(cy() + 3.5)} L${String(cx() - 5.5)},${String(cy() + 3.5)}Z`
              : `M${String(cx())},${String(cy() + 6)} L${String(cx() + 5.5)},${String(cy() - 3.5)} L${String(cx() - 5.5)},${String(cy() - 3.5)}Z`;
          return (
            <g classList={{ "text-info": mark.ally, "text-error": !mark.ally }}>
              <title>{`${formatGameTime(mark.sec)} ${mark.label}`}</title>
              <line x1={cx()} x2={cx()} y1={PAD_TOP - 6} y2={cy()} class="stroke-current/35" stroke-dasharray="2 3" />
              <path d={tip()} class="fill-current stroke-base-100" stroke-width="1.5" />
              <text x={cx()} y={PAD_TOP - 10 - (rows()[index()] ?? 0) * 12} text-anchor="middle" class="fill-current text-[10px]">{shortLabel(mark.label)}</text>
            </g>
          );
        }}
      </For>
      <For each={props.deaths}>
        {(death) => {
          const cx = (): number => scale().x(death.sec);
          const y = HEIGHT - PAD_BOTTOM - 10;
          return (
            <g classList={{ "text-warning": death.gold >= RICH_DEATH_GOLD, "text-base-content": death.gold < RICH_DEATH_GOLD }}>
              <title>{`${t("Mort à")} ${formatGameTime(death.sec)} ${t("avec")} ${death.gold.toLocaleString("fr-FR")} g ${t("en poche")}`}</title>
              <path d={`M${String(cx() - 4)},${String(y)} l8,8 M${String(cx() + 4)},${String(y)} l-8,8`} class="stroke-current" stroke-width="1.6" />
            </g>
          );
        }}
      </For>
    </svg>
  );
}

function extreme(points: readonly GoldPoint[], sign: 1 | -1): GoldPoint | null {
  let best: GoldPoint | null = null;
  for (const point of points) {
    if (point.diff * sign > (best?.diff ?? 0) * sign) { best = point; }
  }
  return best;
}

function Extreme(props: { readonly label: string; readonly point: GoldPoint | null }): JSX.Element {
  return (
    <Show when={props.point}>
      {(point) => (
        <span class="text-[12px] text-muted">
          {props.label} <b class="font-semibold tabular-nums text-base-content">{formatGoldShort(point().diff)}</b> à <span class="tabular-nums">{formatGameTime(point().sec)}</span>
        </span>
      )}
    </Show>
  );
}

function Cross(props: { readonly tone: string }): JSX.Element {
  return <svg width="9" height="9" aria-hidden="true" class={props.tone}><path d="M1 1l7 7M8 1 1 8" class="stroke-current" stroke-width="1.6" /></svg>;
}

function GoldCurve(props: { readonly points: readonly GoldPoint[]; readonly marks: readonly CurveMark[]; readonly deaths: readonly DeathMark[] }): JSX.Element {
  const [width, setWidth] = createSignal(0);
  let box: HTMLDivElement | undefined;
  onMount(() => {
    if (box === undefined) { return; }
    const observer = new ResizeObserver(([entry]) => { if (entry !== undefined) { setWidth(Math.floor(entry.contentRect.width)); } });
    observer.observe(box);
    onCleanup(() => { observer.disconnect(); });
  });
  const lead = (): GoldPoint | null => extreme(props.points, 1);
  const deficit = (): GoldPoint | null => extreme(props.points, -1);
  const rich = (): readonly DeathMark[] => props.deaths.filter((death) => death.gold >= RICH_DEATH_GOLD);
  const summary = (): string =>
    `${t("Courbe d'écart d'or entre les deux équipes.")} ${t("Avance max")} ${formatGoldShort(lead()?.diff ?? 0)}, ${t("retard max")} ${formatGoldShort(deficit()?.diff ?? 0)}.`;
  return (
    <section>
      <div class="mb-1 flex flex-wrap items-baseline gap-x-4 gap-y-1">
        <h3 class="scio-label">{t("Écart d'or")}</h3>
        <span class="flex-1" />
        <Extreme label={t("Avance max")} point={lead()} />
        <Extreme label={t("Retard max")} point={deficit()} />
      </div>
      <div ref={(el) => { box = el; }} class="w-full">
        <Show when={props.points.length > 0} fallback={<p class="text-sm text-muted">{t("Pas de courbe d'or pour cette partie.")}</p>}>
          <Show when={width() > 0}><CurveSvg width={width()} points={props.points} marks={props.marks} deaths={props.deaths} label={summary()} /></Show>
          <Show when={props.deaths.length > 0}>
            <div class="mt-2 flex flex-wrap items-center gap-x-3.5 gap-y-1 text-[11.5px]">
              <span class="flex items-center gap-1.5"><Cross tone="text-base-content" /><span class="text-base-content/70">{t("Tes morts")} ({props.deaths.length})</span></span>
              <Show when={rich().length > 0}>
                <span class="flex items-center gap-1.5 text-warning">
                  <Cross tone="text-warning" />
                  <span class="tabular-nums">{rich().length} {t("avec plus de 1 500 g en poche")} ({rich().map((d) => formatGameTime(d.sec)).join(", ")})</span>
                </span>
              </Show>
            </div>
          </Show>
        </Show>
      </div>
    </section>
  );
}

export function DebriefDetail(props: {
  readonly debrief: MatchDebrief;
  readonly memory: Memory;
  readonly aiProvider: AiProvider;
  readonly elo: EloBracket;
}): JSX.Element {
  const record = (): MatchRecord => props.debrief.record;
  return (
    <article class="@container">
      <DebriefPoster record={record()} />
      <div class="px-6 pb-6">
        <Show when={props.debrief.levels.some((level) => level.badges.length > 0)}>
          <div class="py-[18px]"><LevelEmblems levels={props.debrief.levels} mode={record().mode} elo={props.elo} /></div>
        </Show>
        <div class={SECTION}>
          <Show when={record().timeline.scoreboard.length > 0} fallback={<p class="text-[12px] text-muted">{t("Tableau des joueurs non reçu du client pour cette partie.")}</p>}>
            <Scoreboard debrief={props.debrief} />
          </Show>
        </div>
        <div class={SECTION}><GoldCurve points={record().timeline.gold} marks={props.debrief.marks} deaths={record().timeline.deaths} /></div>
        <Show when={props.debrief.findings.length > 0}>
          <div class={`${SECTION} grid gap-2.5 @2xl:grid-cols-2`}>
            <For each={props.debrief.findings}>{(finding) => <FindingCard finding={finding} />}</For>
          </div>
        </Show>
        <Show when={record().timeline.purchases.length > 0 || record().augments.length > 0}>
          <div class={SECTION}><PurchasesBlock record={record()} /></div>
        </Show>
        <Show when={record().opponent}>
          {(opponent) => <div class={`${SECTION} -mx-4`}><MatchupNoteEditor champion={record().champion} opponent={opponent()} withSave /></div>}
        </Show>
        <Show when={props.aiProvider !== "off" || record().lesson !== null}>
          <div class={SECTION}>
            <LessonBlock debrief={props.debrief} summarizing={props.memory.summarizingId() === record().id} onSummarize={() => { void props.memory.summarize(record().id); }} />
          </div>
        </Show>
      </div>
    </article>
  );
}
