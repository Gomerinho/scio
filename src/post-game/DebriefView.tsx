import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { MatchDebrief, MatchRecord } from "../shared/memory-types";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { AiProvider, EloBracket } from "../shared/types";
import { DebriefPoster, FindingCard, isAram, LessonBlock, PurchasesBlock } from "./DebriefParts";
import { GoldCurve } from "./GoldCurve";
import { LevelEmblems } from "./LevelEmblems";
import { Scoreboard } from "./Scoreboard";

const SECTION = "border-t border-line py-[18px]";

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
          <div class="py-[18px]">
            <LevelEmblems levels={props.debrief.levels} mode={record().mode} elo={props.elo} />
          </div>
        </Show>
        <Show when={record().timeline.scoreboard.length > 0}>
          <div class={SECTION}>
            <Scoreboard lines={record().timeline.scoreboard} outcome={record().outcome} opponent={record().opponent} aram={isAram(record())} />
          </div>
        </Show>
        <div class={SECTION}>
          <GoldCurve points={record().timeline.gold} marks={props.debrief.marks} deaths={record().timeline.deaths} />
        </div>
        <Show when={props.debrief.findings.length > 0}>
          <div class={`${SECTION} grid gap-2.5 @2xl:grid-cols-2`}>
            <For each={props.debrief.findings}>{(finding) => <FindingCard finding={finding} />}</For>
          </div>
        </Show>
        <Show when={record().timeline.purchases.length > 0 || record().augments.length > 0}>
          <div class={SECTION}>
            <PurchasesBlock record={record()} />
          </div>
        </Show>
        <Show when={record().opponent}>
          {(opponent) => (
            <div class={`${SECTION} -mx-4`}>
              <MatchupNoteEditor champion={record().champion} opponent={opponent()} withSave />
            </div>
          )}
        </Show>
        <Show when={props.aiProvider !== "off" || record().lesson !== null}>
          <div class={SECTION}>
            <LessonBlock
              debrief={props.debrief}
              summarizing={props.memory.summarizingId() === record().id}
              onSummarize={() => { void props.memory.summarize(record().id); }}
            />
          </div>
        </Show>
      </div>
    </article>
  );
}

export function DebriefView(props: { readonly memory: Memory; readonly aiProvider: AiProvider; readonly elo: EloBracket }): JSX.Element {
  return (
    <Show
      when={props.memory.debrief()}
      fallback={
        <p class="scio-panel px-6 py-10 text-center text-sm text-muted">
          {t("Pas encore de débrief. Termine une partie et il apparaîtra ici.")}
        </p>
      }
    >
      {(debrief) => (
        <div class="scio-panel overflow-hidden">
          <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.aiProvider} elo={props.elo} />
        </div>
      )}
    </Show>
  );
}
