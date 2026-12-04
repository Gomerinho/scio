import { For, Show, type JSX } from "solid-js";

import { Icon } from "../shared/Icon";
import type { MayhemAugmentEvaluation, MayhemPickAdvice, OfferedCard } from "../shared/types";

const BADGE_BOTTOM_VH = 16;
const REROLL_CHIP_TOP_VH = 72.5;

function anchor(card: OfferedCard): JSX.CSSProperties {
  return {
    left: `${String(card.centerPermille / 10)}%`,
    "max-width": `${String(card.widthPermille / 10)}%`,
  };
}

function CardBadge(props: {
  readonly card: OfferedCard;
  readonly evaluation: MayhemAugmentEvaluation;
  readonly best: boolean;
  readonly aiPick: boolean;
}): JSX.Element {
  return (
    <div
      class="absolute flex -translate-x-1/2 -translate-y-full flex-col items-center gap-0.5 rounded-md border px-2 py-1 text-center font-semibold"
      classList={{
        "border-gold bg-black/85 text-gold": props.best,
        "border-white/20 bg-black/75 text-white/90": !props.best,
      }}
      style={{ ...anchor(props.card), top: `${String(BADGE_BOTTOM_VH)}vh` }}
    >
      <Show when={props.best}>
        <span class="text-xs font-bold uppercase leading-none tracking-[0.08em]">Meilleur</span>
      </Show>
      <span class="tabular-nums leading-none" classList={{ "text-base": props.best, "text-xs": !props.best }}>
        {props.evaluation.tier} {props.evaluation.score.toFixed(1)}
      </span>
      <Show when={props.aiPick}>
        <span class="rounded-sm bg-secondary px-1 text-[10px] font-bold leading-4 text-secondary-content">Choix IA</span>
      </Show>
      <span class="line-clamp-2 w-full text-[10px] font-normal leading-tight text-white/70">{props.evaluation.reason}</span>
    </div>
  );
}

function RerollChip(props: { readonly card: OfferedCard }): JSX.Element {
  return (
    <span
      class="absolute inline-flex -translate-x-1/2 items-center gap-1 rounded-md border border-warning/80 bg-black/80 px-2 py-0.5 text-xs font-bold text-warning"
      style={{ ...anchor(props.card), top: `${String(REROLL_CHIP_TOP_VH)}vh` }}
    >
      <Icon name="reroll" size={12} />
      Relance
    </span>
  );
}

export function AugmentCardBadges(props: {
  readonly cards: readonly OfferedCard[];
  readonly advice: MayhemPickAdvice | null;
  readonly aiPick: number | null;
}): JSX.Element {
  return (
    <Show when={props.advice}>
      {(advice) => (
        <div class="pointer-events-none fixed inset-0">
          <For each={props.cards}>
            {(card, idx) => (
              <>
                <Show when={advice().evaluations[idx()]}>
                  {(evaluation) => (
                    <Show when={evaluation().id.length > 0}>
                      <CardBadge
                        card={card}
                        evaluation={evaluation()}
                        best={advice().bestIndex === idx() && !advice().shouldReroll}
                        aiPick={props.aiPick === idx()}
                      />
                    </Show>
                  )}
                </Show>
                <Show when={advice().rerollIndices.includes(idx())}>
                  <RerollChip card={card} />
                </Show>
              </>
            )}
          </For>
        </div>
      )}
    </Show>
  );
}
