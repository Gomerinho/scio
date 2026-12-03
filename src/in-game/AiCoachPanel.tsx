import { Show, type JSX } from "solid-js";

import { AiRequestButton, indicativeAdvice, type ItemAdvisorAiProps } from "../overlay/ItemAdvisorAi";
import { formatPercent } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl } from "../shared/icons";
import type { MatchAdvice } from "../shared/types";
import { PanelHeader } from "./Panel";

function AdviceBody(props: { readonly advice: MatchAdvice; readonly onSelect: (itemId: number) => void }): JSX.Element {
  return (
    <div class="space-y-3 px-4 py-3">
      <div>
        <div class="text-base font-semibold text-secondary">{props.advice.winConditionLabel}</div>
        <Show when={props.advice.focusPriority}>
          {(focus) => <div class="text-xs text-base-content/70">Focus : {focus()}</div>}
        </Show>
      </div>
      <p class="text-[13px] leading-relaxed text-base-content/75">{props.advice.microReason}</p>
      <button
        type="button"
        class="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left ring-1 ring-secondary/40 hover:bg-secondary/10"
        title="Viser cet item"
        onClick={() => { props.onSelect(props.advice.bestNextItemId); }}
      >
        <GameIcon src={itemIconUrl(props.advice.bestNextItemId)} label={props.advice.bestNextItemName} size={28} />
        <div class="min-w-0 flex-1">
          <div class="truncate text-[13px] font-semibold">{props.advice.bestNextItemName}</div>
          <div class="text-[11px] text-base-content/60">
            Confiance {formatPercent(props.advice.confidence)}
            {props.advice.divergesFromLocal ? " · diffère du calcul local" : ""}
          </div>
        </div>
      </button>
    </div>
  );
}

export function AiCoachPanel(props: { readonly ai: ItemAdvisorAiProps; readonly onSelect: (itemId: number) => void }): JSX.Element {
  return (
    <Show when={props.ai.provider !== "off"}>
      <section class="scio-panel">
        <PanelHeader title="Coach IA" aside={() => <AiRequestButton ai={props.ai} />} />
        <Show
          when={indicativeAdvice(props.ai.envelope)}
          fallback={<p class="px-4 py-3 text-sm text-muted">Demande un avis pour obtenir la condition de victoire et l&apos;item conseillé.</p>}
        >
          {(advice) => <AdviceBody advice={advice()} onSelect={props.onSelect} />}
        </Show>
        <Show when={props.ai.envelope?.budget.fallbackReason}>
          {(reason) => <p class="border-t border-line px-4 py-2 text-[11px] text-warning">{reason()}</p>}
        </Show>
      </section>
    </Show>
  );
}
