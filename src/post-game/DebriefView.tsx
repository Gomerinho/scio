import { For, Show, type JSX } from "solid-js";

import { formatGameTime } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl, itemIconUrl } from "../shared/icons";
import type { Memory } from "../shared/memory";
import type { MatchDebrief, MatchOutcome, Purchase } from "../shared/memory-types";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import type { AiProvider } from "../shared/types";
import { GoldCurve } from "./GoldCurve";

export const OUTCOME_LABELS: Readonly<Record<MatchOutcome, string>> = {
  win: "Victoire",
  loss: "Défaite",
  unknown: "Résultat inconnu",
};

export const OUTCOME_TONES: Readonly<Record<MatchOutcome, string>> = {
  win: "text-success",
  loss: "text-error",
  unknown: "text-muted",
};

function DebriefHeader(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const record = (): MatchDebrief["record"] => props.debrief.record;

  return (
    <header class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
      <GameIcon src={championIconUrl(record().champion)} label={record().champion} size={40} round />
      <div class="min-w-0">
        <h2 class="text-base font-semibold">
          {record().champion}
          <Show when={record().opponent}>{(opponent) => <span class="text-muted"> vs {opponent()}</span>}</Show>
        </h2>
        <p class={`text-sm font-semibold ${OUTCOME_TONES[record().outcome]}`}>{OUTCOME_LABELS[record().outcome]}</p>
      </div>
      <p class="ml-auto flex flex-wrap gap-x-4 text-sm tabular-nums text-muted">
        <span>{formatGameTime(record().durationSec)}</span>
        <span>{`${String(record().kills)}/${String(record().deaths)}/${String(record().assists)}`}</span>
        <span>{`${String(record().creepScore)} CS`}</span>
        <Show when={record().page}>{(page) => <span>{page()}</span>}</Show>
      </p>
    </header>
  );
}

function FindingsList(props: { readonly debrief: MatchDebrief }): JSX.Element {
  return (
    <ul class="space-y-2 text-sm">
      <For each={props.debrief.findings}>
        {(finding) => (
          <li>
            <p>{finding.text}</p>
            <p class="text-muted">{finding.advice}</p>
          </li>
        )}
      </For>
    </ul>
  );
}

function followLabel(recommended: boolean | null): string | null {
  if (recommended === null) {
    return null;
  }
  return recommended ? "Dans le plan" : "Hors plan";
}

function PurchaseChip(props: { readonly purchase: Purchase }): JSX.Element {
  return (
    <li class="flex flex-col items-center gap-0.5" title={props.purchase.name}>
      <span class="relative">
        <GameIcon src={itemIconUrl(props.purchase.itemId)} label={props.purchase.name} size={32} />
        <Show when={followLabel(props.purchase.recommended)}>
          {(label) => (
            <span
              class="absolute -right-1 -bottom-1 flex h-3.5 w-3.5 items-center justify-center rounded-full text-[9px] font-bold text-base-100"
              classList={{ "bg-success": props.purchase.recommended === true, "bg-error": props.purchase.recommended === false }}
              role="img"
              aria-label={label()}
              title={label()}
            >
              <Icon name={props.purchase.recommended === true ? "check" : "close"} size={9} />
            </span>
          )}
        </Show>
      </span>
      <span class="text-[10px] tabular-nums text-muted">{formatGameTime(props.purchase.sec)}</span>
    </li>
  );
}

function LessonBlock(props: {
  readonly debrief: MatchDebrief;
  readonly summarizing: boolean;
  readonly onSummarize: () => void;
}): JSX.Element {
  return (
    <Show
      when={props.debrief.record.lesson}
      fallback={
        <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" disabled={props.summarizing} onClick={() => { props.onSummarize(); }}>
          {props.summarizing ? "Synthèse en cours…" : "Synthèse IA (1 appel)"}
        </button>
      }
    >
      {(lesson) => (
        <div class="space-y-1">
          <h3 class="scio-label">Leçon IA</h3>
          <p class="text-sm">{lesson()}</p>
        </div>
      )}
    </Show>
  );
}

function DebriefCard(props: {
  readonly debrief: MatchDebrief;
  readonly aiProvider: AiProvider;
  readonly summarizing: boolean;
  readonly onSummarize: () => void;
}): JSX.Element {
  return (
    <div class="scio-panel divide-y divide-line">
      <DebriefHeader debrief={props.debrief} />
      <div class="p-4">
        <GoldCurve points={props.debrief.record.timeline.gold} marks={props.debrief.marks} />
      </div>
      <Show when={props.debrief.findings.length > 0}>
        <div class="p-4">
          <FindingsList debrief={props.debrief} />
        </div>
      </Show>
      <Show when={props.debrief.record.timeline.purchases.length > 0}>
        <div class="space-y-2 p-4">
          <h3 class="scio-label">Achats</h3>
          <ul class="flex flex-wrap gap-2">
            <For each={props.debrief.record.timeline.purchases}>{(purchase) => <PurchaseChip purchase={purchase} />}</For>
          </ul>
        </div>
      </Show>
      <Show when={props.aiProvider !== "off" || props.debrief.record.lesson !== null}>
        <div class="p-4">
          <LessonBlock debrief={props.debrief} summarizing={props.summarizing} onSummarize={props.onSummarize} />
        </div>
      </Show>
    </div>
  );
}

export function DebriefDetail(props: {
  readonly debrief: MatchDebrief;
  readonly memory: Memory;
  readonly aiProvider: AiProvider;
}): JSX.Element {
  return (
    <>
      <DebriefCard
        debrief={props.debrief}
        aiProvider={props.aiProvider}
        summarizing={props.memory.summarizingId() === props.debrief.record.id}
        onSummarize={() => { void props.memory.summarize(props.debrief.record.id); }}
      />
      <Show when={props.debrief.record.opponent}>
        {(opponent) => (
          <div class="scio-panel pb-3.5">
            <MatchupNoteEditor champion={props.debrief.record.champion} opponent={opponent()} />
          </div>
        )}
      </Show>
    </>
  );
}

export function DebriefView(props: { readonly memory: Memory; readonly aiProvider: AiProvider }): JSX.Element {
  return (
    <div class="space-y-4">
      <Show
        when={props.memory.debrief()}
        fallback={
          <p class="scio-panel px-6 py-10 text-center text-sm text-muted">
            Pas encore de débrief. Termine une partie et il apparaîtra ici.
          </p>
        }
      >
        {(debrief) => <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.aiProvider} />}
      </Show>
    </div>
  );
}
