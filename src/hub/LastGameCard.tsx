import { For, Show, type JSX } from "solid-js";

import { DebriefPoster } from "../post-game/DebriefParts";
import { LevelEmblems } from "../post-game/LevelEmblems";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { BuildReview, EloBracket, Finding, FirstItem, GoldPoint, MatchDebrief, Purchase } from "../shared/types";
import { Foes, MyScore } from "./LastGameScore";

const TIMING_SLACK_SEC = 30;

function clock(sec: number): string {
  const safe = Math.max(0, Math.floor(sec));
  return `${String(Math.floor(safe / 60))}:${String(safe % 60).padStart(2, "0")}`;
}

interface FirstNote { readonly sec: number; readonly itemId: number; readonly text: string }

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

const isPraise = (finding: Finding, gold: readonly GoldPoint[]): boolean => finding.kind === "peakLead" && gold.some((point) => point.diff > 0);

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

function PurchaseRow(props: { readonly purchases: readonly Purchase[]; readonly firstNote: FirstNote | null }): JSX.Element {
  const title = (purchase: Purchase): string => {
    const note = props.firstNote;
    if (note !== null && note.itemId === purchase.itemId && note.sec === purchase.sec) { return note.text; }
    const head = purchase.recommended === false ? `${purchase.name}, ${t("hors plan Scio")}` : purchase.name;
    return `${head} ${t("à")} ${clock(purchase.sec)}`;
  };
  return (
    <ul class="flex flex-wrap gap-x-3 gap-y-2" aria-label={t("Achats")}>
      <For each={props.purchases}>
        {(purchase) => (
          <li class="flex min-w-9 flex-col items-center gap-1 text-[12px] tabular-nums text-muted" title={title(purchase)}>
            <ItemIcon id={purchase.itemId} name={purchase.name} size={28} />
            {Math.floor(purchase.sec / 60)} min
          </li>
        )}
      </For>
    </ul>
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
        <MyScore debrief={props.debrief} />
        <Foes debrief={props.debrief} />
        <Headline finding={lead()} gold={record().timeline.gold} fallback={firstText()} />
        <Show when={sameGame() && props.review.milestones.length > 0}>
          <PurchaseRow purchases={props.review.milestones} firstNote={firstNote()} />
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
