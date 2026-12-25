import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { Memory } from "../shared/memory";
import type { AiProvider, EloBracket, MatchDebrief, MatchRecord } from "../shared/types";
import { FindingsSection, GamePortrait, LessonSection, PurchasesSection } from "./DebriefParts";
import { GearSection } from "./GearChart";
import { LevelSection } from "./Levels";
import { Scoreboard } from "./Scoreboard";

export function DebriefDetail(props: {
  readonly debrief: MatchDebrief;
  readonly memory: Memory;
  readonly aiProvider: AiProvider;
  readonly elo: EloBracket;
}): JSX.Element {
  const record = (): MatchRecord => props.debrief.record;
  return (
    <article class="space-y-12">
      <GamePortrait record={record()} />
      <Show when={props.debrief.gear} fallback={<p class="text-muted">{t("Pas d'écart d'équipement pour cette partie : Scio n'était pas ouvert, ou elle a duré moins de 10 minutes.")}</p>}>
        {(story) => (
          <Show
            when={story().conclusive}
            fallback={<section><h2 class="text-title">{story().title}</h2><p class="mt-2 text-muted">{story().detail}</p></section>}
          >
            <GearSection debrief={props.debrief} story={story()} />
          </Show>
        )}
      </Show>
      <LevelSection debrief={props.debrief} elo={props.elo} />
      <Scoreboard debrief={props.debrief} />
      <PurchasesSection debrief={props.debrief} />
      <FindingsSection findings={props.debrief.findings} />
      <Show when={record().augments.length > 0}>
        <section>
          <h2 class="text-lg font-semibold">{t("Tes augments")}</h2>
          <ul class="mt-2 space-y-1 text-muted"><For each={record().augments}>{(augment) => <li>{augment}</li>}</For></ul>
        </section>
      </Show>
      <Show when={record().opponent}>
        {(opponent) => <MatchupNoteEditor champion={record().champion} opponent={opponent()} />}
      </Show>
      <Show when={props.aiProvider !== "off" || record().lesson !== null}>
        <LessonSection debrief={props.debrief} summarizing={props.memory.summarizingId() === record().id} onSummarize={() => { void props.memory.summarize(record().id); }} />
      </Show>
    </article>
  );
}
