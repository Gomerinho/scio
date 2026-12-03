import { Show, type JSX } from "solid-js";

import { formatPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl } from "../shared/icons";
import type {
  AiBudgetStatus,
  AiProvider,
  MatchAdvice,
  MatchAdviceEnvelope,
  ScoredItemRecommendation,
} from "../shared/types";

export interface ItemAdvisorAiProps {
  readonly provider: AiProvider;
  readonly prefsKey: string;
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

function confidenceLabel(advice: MatchAdvice): string {
  return `${advice.source === "mock" ? "IA mock" : "IA"} ${formatPercent(advice.confidence)}`;
}

function aiButtonLabel(loading: boolean, budget: AiBudgetStatus | null): string {
  if (loading) {
    return "IA…";
  }
  return budget === null ? "IA" : `IA ${String(budget.callsUsed)}/${String(budget.maxCalls)}`;
}

export function AiRequestButton(props: { readonly ai: ItemAdvisorAiProps }): JSX.Element {
  const budget = (): AiBudgetStatus | null => props.ai.envelope?.budget ?? null;
  const exhausted = (): boolean => {
    const status = budget();
    return status !== null && status.callsUsed >= status.maxCalls;
  };

  return (
    <button
      type="button"
      class="ml-auto rounded-sm border border-secondary/40 px-1.5 text-[10px] font-semibold leading-5 text-secondary tabular-nums hover:bg-secondary/15 disabled:opacity-40"
      disabled={props.ai.loading || exhausted()}
      title={props.ai.envelope?.budget.fallbackReason ?? "Demander un avis IA"}
      onClick={() => { props.ai.onRequest(); }}
    >
      {aiButtonLabel(props.ai.loading, budget())}
    </button>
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
    <Show when={props.ai.provider !== "off" && (active() !== null || props.showDetails)}>
      <div class="flex items-center gap-2 text-[10px]">
        <Show when={outsideTopThree()}>
          {(alt) => (
            <button
              type="button"
              class="flex items-center gap-1 rounded-sm text-secondary hover:bg-secondary/10"
              title={`${confidenceLabel(alt())} — ${alt().microReason}`}
              onClick={() => {
                props.onSelectTarget(alt().bestNextItemId);
                props.onQuickAction();
              }}
            >
              <GameIcon src={itemIconUrl(alt().bestNextItemId)} label={alt().bestNextItemName} size={18} class="ring-1 ring-secondary/60" />
              <span class="font-semibold">Alt. IA</span>
            </button>
          )}
        </Show>
        <Show when={active()}>
          {(adv) => (
            <span class="truncate text-secondary/90" title={adv().focusPriority ?? adv().winConditionLabel}>
              {adv().winConditionLabel}
            </span>
          )}
        </Show>
        <Show when={props.showDetails}>
          <AiRequestButton ai={props.ai} />
        </Show>
      </div>
    </Show>
  );
}
