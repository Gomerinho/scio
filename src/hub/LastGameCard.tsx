import { For, Show, type JSX } from "solid-js";

import { DebriefPoster } from "../post-game/DebriefParts";
import { diffAt } from "../post-game/DebriefView";
import { LevelEmblems } from "../post-game/LevelEmblems";
import { formatGold } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { BuildReview, DeathMark, EloBracket, Finding, FirstItem, GoldPoint, MatchDebrief, Moment, Purchase } from "../shared/types";

const TIMING_SLACK_SEC = 30;
const ICON = 24;
const CLUSTER_SHARE = 0.045;
const TICK_SEC = 300;
const LABEL_CHAR_SHARE = 0.008;
const LABEL_GAP_SHARE = 0.04;
const CURVE_HEIGHT = 40;

function clock(sec: number): string {
  const safe = Math.max(0, Math.floor(sec));
  return `${String(Math.floor(safe / 60))}:${String(safe % 60).padStart(2, "0")}`;
}

function formatGap(sec: number): string {
  const minutes = Math.floor(sec / 60);
  const rest = sec % 60;
  if (minutes === 0) { return `${String(rest)} s`; }
  return rest === 0 ? `${String(minutes)} min` : `${String(minutes)} min ${String(rest)} s`;
}

function timingText(first: FirstItem, champion: string): string {
  const head = `${first.item} ${t("à")} ${clock(first.sec)}`;
  if (first.averageSec === null) { return head; }
  const gap = first.averageSec - first.sec;
  if (Math.abs(gap) < TIMING_SLACK_SEC) { return `${head}, ${t("dans ta moyenne sur")} ${champion}`; }
  const way = gap > 0 ? t("plus tôt") : t("plus tard");
  return `${head}, ${formatGap(Math.abs(gap))} ${way} ${t("que ta moyenne sur")} ${champion}`;
}

function place(purchases: readonly Purchase[], duration: number): readonly { readonly purchase: Purchase; readonly shift: number }[] {
  let lastSec = Number.NEGATIVE_INFINITY;
  let shift = 0;
  return purchases.map((purchase) => {
    shift = (purchase.sec - lastSec) / duration < CLUSTER_SHARE ? shift + 1 : 0;
    lastSec = purchase.sec;
    return { purchase, shift };
  });
}

function momentLabel(moment: Moment): string {
  return moment.fromSec === moment.toSec ? clock(moment.fromSec) : `${clock(moment.fromSec)}–${clock(moment.toSec)}`;
}

interface KeyMoment { readonly finding: Finding; readonly moment: Moment; readonly signal: boolean }

const isPraise = (finding: Finding, gold: readonly GoldPoint[]): boolean => finding.kind === "peakLead" && gold.some((point) => point.diff > 0);

function keyMoments(findings: readonly Finding[], gold: readonly GoldPoint[]): readonly KeyMoment[] {
  return findings.slice(0, 2).flatMap((finding, index) => (finding.moment === null ? [] : [{ finding, moment: finding.moment, signal: index === 0 && !isPraise(finding, gold) }]));
}

function Headline(props: { readonly finding: Finding | null; readonly gold: readonly GoldPoint[]; readonly fallback: string | null }): JSX.Element {
  const keep = (): boolean => props.finding !== null && isPraise(props.finding, props.gold);
  return (
    <Show
      when={props.finding}
      fallback={<Show when={props.fallback}>{(text) => <p class="text-[14px] text-base-content">{text()}</p>}</Show>}
    >
      {(finding) => (
        <div class="flex items-start gap-3">
          <Icon name={keep() ? "check" : "alert"} size={16} class={keep() ? "mt-0.5 shrink-0 text-base-content/70" : "mt-0.5 shrink-0 text-warning"} />
          <div class="min-w-0">
            <p class="text-[14px] text-base-content">{finding().text}</p>
            <p class="mt-1 text-[14px] text-base-content/70">{finding().advice}</p>
          </div>
        </div>
      )}
    </Show>
  );
}

function curvePath(points: readonly GoldPoint[], duration: number, top: number): { readonly line: string; readonly area: string } {
  const x = (sec: number): string => ((Math.min(sec, duration) / duration) * 1000).toFixed(1);
  const y = (diff: number): string => (CURVE_HEIGHT / 2 - (diff / top) * (CURVE_HEIGHT / 2 - 2)).toFixed(1);
  const line = points.map((p, i) => `${i === 0 ? "M" : "L"}${x(p.sec)},${y(p.diff)}`).join(" ");
  const first = points[0];
  const last = points.at(-1);
  const zero = String(CURVE_HEIGHT / 2);
  const area = first === undefined || last === undefined ? "" : `${line} L${x(last.sec)},${zero} L${x(first.sec)},${zero} Z`;
  return { line, area };
}

interface FirstNote { readonly sec: number; readonly itemId: number; readonly text: string }
type Share = (sec: number) => number;
const pctOf = (share: Share, sec: number): string => `${String(share(sec) * 100)}%`;

function ItemTrack(props: { readonly purchases: readonly Purchase[]; readonly duration: number; readonly share: Share; readonly firstNote: FirstNote | null }): JSX.Element {
  const itemTitle = (purchase: Purchase): string => {
    const note = props.firstNote;
    if (note !== null && note.itemId === purchase.itemId && note.sec === purchase.sec) { return note.text; }
    const head = purchase.recommended === false ? `${purchase.name}, ${t("hors plan Scio")}` : purchase.name;
    return `${head} ${t("à")} ${clock(purchase.sec)}`;
  };
  return (
    <div class="relative h-6">
      <For each={place(props.purchases, props.duration)}>
        {(placed) => (
          <span
            class="absolute top-0"
            style={{ left: `calc(${pctOf(props.share, placed.purchase.sec)} - ${String(ICON / 2 - placed.shift * (ICON + 4))}px)` }}
            title={itemTitle(placed.purchase)}
          >
            <ItemIcon
              id={placed.purchase.itemId}
              name={placed.purchase.name}
              size={ICON}
              class={placed.purchase.recommended === false ? "outline-1 outline-offset-2 outline-base-content/60 outline-dashed" : ""}
            />
          </span>
        )}
      </For>
    </div>
  );
}

function CurveTrack(props: { readonly gold: readonly GoldPoint[]; readonly deaths: readonly DeathMark[]; readonly moments: readonly KeyMoment[]; readonly duration: number; readonly share: Share }): JSX.Element {
  const top = (): number => Math.max(1000, ...props.gold.map((p) => Math.abs(p.diff)));
  const path = (): { readonly line: string; readonly area: string } => curvePath(props.gold, props.duration, top());
  const deathTop = (sec: number): string =>
    props.gold.length === 0 ? "50%" : `${String(50 - (diffAt(props.gold, sec) / top()) * 45)}%`;
  return (
    <div class="relative mt-2" style={{ height: `${String(CURVE_HEIGHT)}px` }}>
      <For each={props.moments}>
        {(key) => (
          <span
            class="absolute inset-y-0 min-w-0.5 border-x"
            classList={{ "border-warning/60 bg-warning/15": key.signal, "border-base-content/30 bg-base-content/5": !key.signal }}
            style={{ left: pctOf(props.share, key.moment.fromSec), width: `${String((props.share(key.moment.toSec) - props.share(key.moment.fromSec)) * 100)}%` }}
            title={key.finding.text}
          />
        )}
      </For>
      <svg viewBox={`0 0 1000 ${String(CURVE_HEIGHT)}`} preserveAspectRatio="none" class="absolute inset-0 size-full overflow-visible" aria-hidden="true">
        <line x1="0" x2="1000" y1={CURVE_HEIGHT / 2} y2={CURVE_HEIGHT / 2} class="stroke-base-300" stroke-width="1" vector-effect="non-scaling-stroke" />
        <Show when={props.gold.length > 1}>
          <path d={path().area} class="fill-base-content/8" />
          <path d={path().line} class="fill-none stroke-base-content/70" stroke-width="1.5" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
        </Show>
      </svg>
      <For each={props.deaths}>
        {(death) => (
          <span
            class="absolute size-2 -translate-1/2 rounded-full border-2 border-base-100 bg-base-content"
            style={{ left: pctOf(props.share, death.sec), top: deathTop(death.sec) }}
            title={`${t("Mort à")} ${clock(death.sec)} ${t("avec")} ${formatGold(death.gold)} ${t("en poche")}`}
          />
        )}
      </For>
    </div>
  );
}

function anchor(at: number): string {
  if (at < 0.08) { return "translate-x-0"; }
  return at > 0.92 ? "-translate-x-full" : "-translate-x-1/2";
}

function AxisTrack(props: { readonly moments: readonly KeyMoment[]; readonly duration: number; readonly share: Share }): JSX.Element {
  const center = (key: KeyMoment): number => props.share((key.moment.fromSec + key.moment.toSec) / 2);
  const reach = (key: KeyMoment): number => momentLabel(key.moment).length * LABEL_CHAR_SHARE + LABEL_GAP_SHARE;
  const labelled = (): readonly KeyMoment[] => {
    const [lead, other] = props.moments;
    if (lead === undefined) { return []; }
    return other === undefined || Math.abs(center(other) - center(lead)) < reach(other) + reach(lead) - LABEL_GAP_SHARE ? [lead] : [lead, other];
  };
  const ticks = (): readonly number[] =>
    Array.from({ length: Math.floor(props.duration / TICK_SEC) }, (_, i) => (i + 1) * TICK_SEC)
      .filter((sec) => sec < props.duration)
      .filter((sec) => labelled().every((key) => Math.abs(props.share(sec) - center(key)) > reach(key)));
  return (
    <div class="relative mt-1 h-4 text-[12px] leading-4 tabular-nums">
      <For each={ticks()}>
        {(sec) => <span class="absolute -translate-x-1/2 text-muted" style={{ left: pctOf(props.share, sec) }}>{String(sec / 60)}</span>}
      </For>
      <For each={labelled()}>
        {(key) => (
          <span
            class={`absolute whitespace-nowrap ${anchor(center(key))}`}
            classList={{ "text-warning": key.signal, "text-base-content/70": !key.signal }}
            style={{ left: `${String(center(key) * 100)}%` }}
          >
            {momentLabel(key.moment)}
          </span>
        )}
      </For>
    </div>
  );
}

function BuildTimeline(props: {
  readonly purchases: readonly Purchase[];
  readonly deaths: readonly DeathMark[];
  readonly gold: readonly GoldPoint[];
  readonly durationSec: number;
  readonly moments: readonly KeyMoment[];
  readonly firstNote: FirstNote | null;
}): JSX.Element {
  const duration = (): number => Math.max(60, props.durationSec);
  const share: Share = (sec) => Math.min(Math.max(0, sec), duration()) / duration();
  return (
    <div class="mx-3">
      <ItemTrack purchases={props.purchases} duration={duration()} share={share} firstNote={props.firstNote} />
      <CurveTrack gold={props.gold} deaths={props.deaths} moments={props.moments} duration={duration()} share={share} />
      <AxisTrack moments={props.moments} duration={duration()} share={share} />
    </div>
  );
}

function DebriefLink(props: { readonly onOpen: () => void }): JSX.Element {
  return (
    <button type="button" class="inline-flex items-center gap-1 text-[12px] font-medium text-base-content/70 hover:text-base-content" onClick={() => { props.onOpen(); }}>
      {t("Ouvrir le débrief complet")}
      <Icon name="chevronRight" size={12} />
    </button>
  );
}

export function LastGameCard(props: {
  readonly debrief: MatchDebrief;
  readonly review: BuildReview;
  readonly elo: EloBracket;
  readonly onOpenDebrief: () => void;
}): JSX.Element {
  const record = (): MatchDebrief["record"] => props.debrief.record;
  const sameGame = (): boolean => props.review.matchId === record().id;
  const lead = (): Finding | null => props.debrief.findings[0] ?? null;
  const first = (): FirstItem | null => (sameGame() ? props.review.firstItem : null);
  const firstText = (): string | null => {
    const item = first();
    return item === null ? null : timingText(item, record().champion);
  };
  const firstNote = (): FirstNote | null => {
    const item = first();
    const text = firstText();
    return item === null || text === null ? null : { sec: item.sec, itemId: item.itemId, text };
  };
  return (
    <section class="@container min-w-0 overflow-hidden rounded-xl border border-line">
      <DebriefPoster record={record()} compact />
      <div class="space-y-4 p-4">
        <Headline finding={lead()} gold={record().timeline.gold} fallback={firstText()} />
        <Show when={sameGame() && props.review.milestones.length > 0}>
          <BuildTimeline
            purchases={props.review.milestones}
            deaths={record().timeline.deaths}
            gold={record().timeline.gold}
            durationSec={record().durationSec}
            moments={keyMoments(props.debrief.findings, record().timeline.gold)}
            firstNote={firstNote()}
          />
        </Show>
        <LevelEmblems levels={props.debrief.levels} mode={record().mode} elo={props.elo} compact />
      </div>
      <Show when={record().opponent} fallback={<div class="px-4 pb-4"><DebriefLink onOpen={props.onOpenDebrief} /></div>}>
        {(opponent) => (
          <div class="pb-4">
            <MatchupNoteEditor champion={record().champion} opponent={opponent()} withSave rows={2} extra={() => <DebriefLink onOpen={props.onOpenDebrief} />} />
          </div>
        )}
      </Show>
    </section>
  );
}
