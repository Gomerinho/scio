import { Show, type JSX } from "solid-js";

import { formatGold, formatWinRate } from "../shared/format";
import type {
  AiBudgetStatus,
  AiProvider,
  MatchAdvice,
  MatchAdviceEnvelope,
  ScoredItemRecommendation,
} from "../shared/types";

export interface ItemAdvisorAiProps {
  readonly provider: AiProvider;
  readonly envelope: MatchAdviceEnvelope | null;
  readonly loading: boolean;
  readonly onRequest: () => void;
}

export function indicativeAdvice(envelope: MatchAdviceEnvelope | null): MatchAdvice | null {
  if (envelope === null) {
    return null;
  }
  const adv = envelope.advice;
  return adv.source !== "localHeuristic" && adv.meetsConfidenceThreshold ? adv : null;
}

export function aiConfidenceLabel(advice: MatchAdvice): string {
  const prefix = advice.source === "mock" ? "IA Mock" : "IA";
  return `${prefix} ${String(Math.round(advice.confidence * 100))}%`;
}

export function AiCandidateBadge(props: { readonly advice: MatchAdvice | null }): JSX.Element {
  return (
    <Show when={props.advice}>
      {(ai) => (
        <div class="mt-1 flex items-center gap-1.5">
          <span
            class="badge badge-xs font-semibold tabular-nums"
            classList={{
              "badge-secondary": ai().divergesFromLocal,
              "badge-info": !ai().divergesFromLocal,
            }}
          >
            {aiConfidenceLabel(ai())} • {ai().microReason}
          </span>
        </div>
      )}
    </Show>
  );
}

export function ItemCandidateRow(props: {
  readonly item: ScoredItemRecommendation;
  readonly rank: number;
  readonly selected: boolean;
  readonly showDetails: boolean;
  readonly aiMatch: MatchAdvice | null;
  readonly onSelect: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="w-full rounded px-2 py-1 text-left transition-colors"
      classList={{
        "bg-primary/15 border border-primary/40": props.selected,
        "bg-base-200/50 hover:bg-base-200/80 border border-transparent": !props.selected,
      }}
      onClick={() => {
        props.onSelect();
      }}
    >
      <div class="flex items-center justify-between gap-2 text-xs">
        <span class="truncate font-semibold">
          {props.rank}. {props.item.name}
        </span>
        <span class="shrink-0 text-[11px] text-accent tabular-nums">
          {formatGold(props.item.remainingCost)}
        </span>
      </div>
      <div class="mt-0.5 flex items-center justify-between gap-2 text-[11px] text-base-content/70">
        <span class="truncate">{props.item.shortReason}</span>
        <Show when={props.item.slotWinRate !== null}>
          <span class="shrink-0 tabular-nums text-success">
            WR {formatWinRate(props.item.slotWinRate ?? 0.5)}
          </span>
        </Show>
      </div>
      <AiCandidateBadge advice={props.aiMatch} />
      <Show when={props.showDetails}>
        <p class="mt-1 text-[10px] leading-snug text-base-content/65">
          {props.item.detailedReason} (Core {Math.round(props.item.coreWrScore * 100)} / Menace{" "}
          {Math.round(props.item.threatMatchScore * 100)})
        </p>
      </Show>
    </button>
  );
}

function AiMacroTags(props: {
  readonly advice: MatchAdvice | null;
  readonly showDetails: boolean;
}): JSX.Element {
  return (
    <Show when={props.advice}>
      {(adv) => (
        <div class="flex flex-wrap items-center gap-1">
          <span class="badge badge-outline badge-secondary badge-xs">
            {adv().winConditionLabel}
          </span>
          <Show when={adv().focusPriority}>
            {(focus) => <span class="text-base-content/70">Focus : {focus()}</span>}
          </Show>
          <Show when={props.showDetails && adv().componentPriorityName !== null}>
            <span class="text-base-content/60">• Comp. {adv().componentPriorityName}</span>
          </Show>
        </div>
      )}
    </Show>
  );
}

function formatAiButtonLabel(loading: boolean, budget: AiBudgetStatus | null): string {
  if (loading) {
    return "IA…";
  }
  if (budget === null) {
    return "Avis IA";
  }
  return `Avis IA (${String(budget.callsUsed)}/${String(budget.maxCalls)})`;
}

function AiRequestControls(props: {
  readonly ai: ItemAdvisorAiProps;
  readonly onQuickAction: () => void;
}): JSX.Element {
  const budget = (): AiBudgetStatus | null => props.ai.envelope?.budget ?? null;
  const fallbackNote = (): string | null => {
    const env = props.ai.envelope;
    return env?.advice.source === "localHeuristic" ? env.budget.fallbackReason : null;
  };
  const exhausted = (): boolean => {
    const status = budget();
    return status !== null && status.callsUsed >= status.maxCalls;
  };

  return (
    <div class="ml-auto flex items-center gap-1.5">
      <Show when={fallbackNote()}>
        {(reason) => <span class="text-base-content/55">{reason()}</span>}
      </Show>
      <button
        type="button"
        class="btn btn-xs btn-outline btn-secondary h-5 min-h-0 px-1.5 text-[10px] tabular-nums"
        disabled={props.ai.loading || exhausted()}
        onClick={() => {
          props.ai.onRequest();
          props.onQuickAction();
        }}
      >
        {formatAiButtonLabel(props.ai.loading, budget())}
      </button>
    </div>
  );
}

export function AiIndicativeFooter(props: {
  readonly ai: ItemAdvisorAiProps;
  readonly topThree: readonly ScoredItemRecommendation[];
  readonly showDetails: boolean;
  readonly onSelectTarget: (itemId: number | null) => void;
  readonly onQuickAction: () => void;
}): JSX.Element {
  const active = (): MatchAdvice | null => indicativeAdvice(props.ai.envelope);
  const outsideTopThree = (): MatchAdvice | null => {
    const adv = active();
    if (adv === null || props.topThree.some((item) => item.itemId === adv.bestNextItemId)) {
      return null;
    }
    return adv;
  };

  return (
    <Show when={props.ai.provider !== "off"}>
      <div class="mt-1.5 space-y-1">
        <Show when={outsideTopThree()}>
          {(alt) => (
            <button
              type="button"
              class="w-full rounded border border-secondary/40 bg-secondary/10 px-2 py-1 text-left text-[11px] text-secondary hover:bg-secondary/20"
              onClick={() => {
                props.onSelectTarget(alt().bestNextItemId);
                props.onQuickAction();
              }}
            >
              Alternative {aiConfidenceLabel(alt())} : <strong>{alt().bestNextItemName}</strong> •{" "}
              {alt().microReason}
            </button>
          )}
        </Show>

        <div class="flex flex-wrap items-center justify-between gap-1.5 text-[10px]">
          <AiMacroTags advice={active()} showDetails={props.showDetails} />
          <Show when={props.showDetails}>
            <AiRequestControls ai={props.ai} onQuickAction={props.onQuickAction} />
          </Show>
        </div>
      </div>
    </Show>
  );
}
