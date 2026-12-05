import { For, Show, type JSX } from "solid-js";

import { DebriefPoster } from "../post-game/DebriefParts";
import { LevelEmblems } from "../post-game/LevelEmblems";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import { formatGameTime } from "../shared/format";
import { Icon } from "../shared/Icon";
import { t } from "../shared/i18n";
import type { BuildReview, FirstItem, MatchDebrief } from "../shared/memory-types";
import type { EloBracket } from "../shared/types";
import { BuildLegend, BuildTimeline } from "./BuildTimeline";

const TIMING_SLACK_SEC = 30;

function formatGap(sec: number): string {
  const minutes = Math.floor(sec / 60);
  const rest = sec % 60;
  if (minutes === 0) {
    return `${String(rest)} s`;
  }
  return rest === 0 ? `${String(minutes)} min` : `${String(minutes)} min ${String(rest)} s`;
}
const MAX_FINDINGS = 2;

function timingText(first: FirstItem, champion: string): { readonly text: string; readonly late: boolean } {
  const head = `${first.item} ${t("à")} ${formatGameTime(first.sec)}`;
  if (first.averageSec === null) {
    return { text: head, late: false };
  }
  const gap = first.averageSec - first.sec;
  if (Math.abs(gap) < TIMING_SLACK_SEC) {
    return { text: `${head}, ${t("dans ta moyenne sur")} ${champion}.`, late: false };
  }
  const way = gap > 0 ? t("plus tôt") : t("plus tard");
  return { text: `${head}, ${formatGap(Math.abs(gap))} ${way} ${t("que ta moyenne sur")} ${champion}.`, late: gap < 0 };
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
              <span class="@max-[560px]:hidden"><BuildLegend /></span>
            </div>
            <BuildTimeline purchases={props.review.milestones} deaths={record().timeline.deaths} durationSec={record().durationSec} />
          </div>
        </Show>
        <Callout debrief={props.debrief} first={sameGame() ? props.review.firstItem : null} />
      </div>
      <Show when={record().opponent} fallback={<div class="px-4 pt-1 pb-3"><DebriefLink onOpen={props.onOpenDebrief} /></div>}>
        {(opponent) => (
          <div class="pb-3.5">
            <MatchupNoteEditor
              champion={record().champion}
              opponent={opponent()}
              withSave
              rows={2}
              extra={() => <DebriefLink onOpen={props.onOpenDebrief} />}
            />
          </div>
        )}
      </Show>
    </section>
  );
}
