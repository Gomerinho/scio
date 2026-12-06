import { For, Show, type JSX } from "solid-js";

import { DebriefPoster } from "../post-game/DebriefParts";
import { LevelEmblems } from "../post-game/LevelEmblems";
import { formatGameTime, formatGold } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { BuildReview, DeathMark, EloBracket, FirstItem, MatchDebrief, Purchase } from "../shared/types";

const TIMING_SLACK_SEC = 30;
const MAX_FINDINGS = 2;
const ICON = 28;
const CLUSTER_SHARE = 0.045;
const TICK_SEC = 300;
const LOUD_DEATH_GOLD = 1500;

function formatGap(sec: number): string {
  const minutes = Math.floor(sec / 60);
  const rest = sec % 60;
  if (minutes === 0) { return `${String(rest)} s`; }
  return rest === 0 ? `${String(minutes)} min` : `${String(minutes)} min ${String(rest)} s`;
}

function timingText(first: FirstItem, champion: string): { readonly text: string; readonly late: boolean } {
  const head = `${first.item} ${t("à")} ${formatGameTime(first.sec)}`;
  if (first.averageSec === null) { return { text: head, late: false }; }
  const gap = first.averageSec - first.sec;
  if (Math.abs(gap) < TIMING_SLACK_SEC) { return { text: `${head}, ${t("dans ta moyenne sur")} ${champion}.`, late: false }; }
  const way = gap > 0 ? t("plus tôt") : t("plus tard");
  return { text: `${head}, ${formatGap(Math.abs(gap))} ${way} ${t("que ta moyenne sur")} ${champion}.`, late: gap < 0 };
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

function PlanMark(props: { readonly recommended: boolean | null }): JSX.Element {
  return (
    <Show when={props.recommended !== null}>
      <span
        class="mt-1 flex size-[15px] items-center justify-center rounded-full"
        classList={{ "bg-base-content/12 text-base-content": props.recommended === true, "border-[1.5px] border-warning text-warning": props.recommended === false }}
        role="img"
        aria-label={props.recommended === true ? t("Dans le plan Scio") : t("Hors plan")}
      >
        <Show when={props.recommended === true} fallback={<span class="text-[11px] leading-none font-bold">≠</span>}>
          <Icon name="check" size={10} />
        </Show>
      </span>
    </Show>
  );
}

function BuildTimeline(props: { readonly purchases: readonly Purchase[]; readonly deaths: readonly DeathMark[]; readonly durationSec: number }): JSX.Element {
  const duration = (): number => Math.max(60, props.durationSec);
  const pct = (sec: number): string => `${String((Math.min(sec, duration()) / duration()) * 100)}%`;
  const ticks = (): readonly number[] =>
    Array.from({ length: Math.floor(duration() / TICK_SEC) }, (_, i) => (i + 1) * TICK_SEC).filter((sec) => sec < duration());
  return (
    <div class="relative mx-1.5 h-[84px]">
      <span class="absolute inset-x-0 top-[40px] h-0.5 rounded-[1px] bg-base-300" />
      <For each={ticks()}>
        {(sec) => <span class="absolute top-[50px] -translate-x-1/2 text-[10.5px] tabular-nums text-muted" style={{ left: pct(sec) }}>{String(sec / 60)}</span>}
      </For>
      <For each={props.deaths}>
        {(death) => (
          <span class="absolute top-[35px] flex -translate-x-1/2 flex-col items-center text-error" style={{ left: pct(death.sec) }} title={`${t("Mort à")} ${formatGameTime(death.sec)} · ${formatGold(death.gold)}`}>
            <Icon name="close" size={11} />
            <Show when={death.gold >= LOUD_DEATH_GOLD}>
              <span class="mt-3 text-[10.5px] whitespace-nowrap tabular-nums">{formatGameTime(death.sec)} · {formatGold(death.gold)}</span>
            </Show>
          </span>
        )}
      </For>
      <For each={place(props.purchases, duration())}>
        {(placed) => (
          <span
            class="absolute top-1 flex flex-col items-center"
            style={{ left: `calc(${pct(placed.purchase.sec)} - ${String(ICON / 2 - placed.shift * (ICON + 2))}px)` }}
            title={`${placed.purchase.name} · ${formatGameTime(placed.purchase.sec)}`}
          >
            <ItemIcon
              id={placed.purchase.itemId}
              name={placed.purchase.name}
              size={ICON}
              class={placed.purchase.recommended === false ? "outline-[1.5px] outline-offset-2 outline-warning outline-dashed" : ""}
            />
            <PlanMark recommended={placed.purchase.recommended} />
          </span>
        )}
      </For>
    </div>
  );
}

function Callout(props: { readonly debrief: MatchDebrief; readonly first: FirstItem | null }): JSX.Element {
  const findings = (): MatchDebrief["findings"] => props.debrief.findings.slice(0, MAX_FINDINGS);
  return (
    <Show when={props.first !== null || findings().length > 0}>
      <div class="space-y-1.5 rounded-[10px] bg-base-200 px-3 py-2.5 text-[12.5px] leading-[1.45] text-base-content/70 @max-[560px]:hidden">
        <Show when={props.first}>
          {(first) => {
            const timing = (): { readonly text: string; readonly late: boolean } => timingText(first(), props.debrief.record.champion);
            return <p classList={{ "text-warning": timing().late, "text-base-content": !timing().late }}>{timing().text}</p>;
          }}
        </Show>
        <For each={findings()}>
          {(finding) => (
            <p class="flex items-start gap-2">
              <Icon name={finding.kind === "peakLead" ? "check" : "alert"} size={13} class={finding.kind === "peakLead" ? "mt-0.5 shrink-0" : "mt-0.5 shrink-0 text-warning"} />
              <span>{finding.text}</span>
            </p>
          )}
        </For>
      </div>
    </Show>
  );
}

function DebriefLink(props: { readonly onOpen: () => void }): JSX.Element {
  return (
    <button type="button" class="inline-flex items-center gap-1 text-[12px] font-semibold text-base-content/70 hover:text-base-content" onClick={() => { props.onOpen(); }}>
      {t("Ouvrir le débrief complet")}
      <Icon name="chevronRight" size={13} />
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
  return (
    <section class="@container min-w-0 overflow-hidden rounded-xl border border-line">
      <DebriefPoster record={record()} compact />
      <div class="space-y-3 px-4 pt-3 pb-1">
        <LevelEmblems levels={props.debrief.levels} mode={record().mode} elo={props.elo} compact />
        <Show when={sameGame() && props.review.milestones.length > 0}>
          <div>
            <div class="mb-1.5 flex flex-wrap items-center gap-x-3 gap-y-1">
              <h3 class="scio-label">{t("Ton build, minute par minute")}</h3>
              <span class="flex-1" />
              <span class="flex items-center gap-3.5 text-[11.5px] text-muted @max-[560px]:hidden">
                <span class="flex items-center gap-1.5"><PlanMark recommended={true} />{t("dans le plan Scio")}</span>
                <span class="flex items-center gap-1.5"><PlanMark recommended={false} />{t("hors plan")}</span>
                <span class="flex items-center gap-1.5"><Icon name="close" size={11} class="text-error" />{t("mort")}</span>
              </span>
            </div>
            <BuildTimeline purchases={props.review.milestones} deaths={record().timeline.deaths} durationSec={record().durationSec} />
          </div>
        </Show>
        <Callout debrief={props.debrief} first={sameGame() ? props.review.firstItem : null} />
      </div>
      <Show when={record().opponent} fallback={<div class="px-4 pt-1 pb-3"><DebriefLink onOpen={props.onOpenDebrief} /></div>}>
        {(opponent) => (
          <div class="pb-3.5">
            <MatchupNoteEditor champion={record().champion} opponent={opponent()} withSave rows={2} extra={() => <DebriefLink onOpen={props.onOpenDebrief} />} />
          </div>
        )}
      </Show>
    </section>
  );
}
