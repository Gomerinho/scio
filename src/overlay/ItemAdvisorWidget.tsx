import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGold, formatSlotLabel, formatWinRate } from "../shared/format";
import type {
  BackBasket,
  ComponentOrderPlan,
  InGameState,
  MatchDecision,
  ScoredItemRecommendation,
  SittingComponentRecommendation,
  SkillKey,
} from "../shared/types";

interface ItemAdvisorWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly targetItemId: number | null;
  readonly interactive: boolean;
  readonly onSelectTarget: (itemId: number | null) => void;
  readonly onQuickAction: () => void;
}

function SkillReminder(props: {
  readonly priority: readonly SkillKey[];
  readonly order: readonly SkillKey[];
}): JSX.Element {
  return (
    <Show when={props.priority.length > 0}>
      <span class="badge badge-outline badge-xs font-semibold tabular-nums">
        {props.priority.join(" > ")}
        <Show when={props.order.length > 0}>
          <span class="ml-1 text-base-content/55">({props.order.slice(0, 6).join("")})</span>
        </Show>
      </span>
    </Show>
  );
}

function SittingBanner(props: {
  readonly items: readonly SittingComponentRecommendation[];
}): JSX.Element {
  const top = (): SittingComponentRecommendation | undefined => props.items[0];
  return (
    <Show when={top()}>
      {(sitting) => (
        <div class="mt-2 flex items-center justify-between gap-2 rounded bg-warning/15 px-2 py-1 text-xs border border-warning/35">
          <span class="font-semibold text-warning">
            Tampon : {sitting().name} ({formatGold(sitting().remainingCost)})
          </span>
          <span class="text-[11px] text-base-content/80">{sitting().shortReason}</span>
        </div>
      )}
    </Show>
  );
}

function ItemCandidateRow(props: {
  readonly item: ScoredItemRecommendation;
  readonly rank: number;
  readonly selected: boolean;
  readonly showDetails: boolean;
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
      <Show when={props.showDetails}>
        <p class="mt-1 text-[10px] leading-snug text-base-content/65">
          {props.item.detailedReason} (Core {Math.round(props.item.coreWrScore * 100)} / Menace{" "}
          {Math.round(props.item.threatMatchScore * 100)})
        </p>
      </Show>
    </button>
  );
}

function ComponentChain(props: {
  readonly order: ComponentOrderPlan;
  readonly showDetails: boolean;
}): JSX.Element {
  return (
    <div class="mt-2 rounded bg-base-200/55 px-2 py-1.5 border border-base-300/60">
      <div class="flex items-center justify-between text-[11px] text-base-content/65">
        <span>Ordre : {props.order.targetName}</span>
        <span class="tabular-nums">Reste {formatGold(props.order.totalRemainingCost)}</span>
      </div>
      <div class="mt-1 flex flex-wrap items-center gap-1 text-xs">
        <For each={props.order.steps}>
          {(step, idx) => (
            <>
              <Show when={idx() > 0}>
                <span class="text-base-content/40">→</span>
              </Show>
              <span class="badge badge-neutral badge-xs tabular-nums">
                {idx() + 1}. {step.name} ({formatGold(step.remainingCost)})
              </span>
            </>
          )}
        </For>
        <Show when={props.order.combineCost > 0}>
          <span class="text-base-content/40">→</span>
          <span class="text-[11px] text-base-content/70 tabular-nums">
            Finir ({formatGold(props.order.combineCost)})
          </span>
        </Show>
      </div>
      <Show when={props.showDetails && props.order.steps.length > 0}>
        <div class="mt-1.5 space-y-0.5 text-[10px] text-base-content/60">
          <For each={props.order.steps}>
            {(step) => (
              <div>
                {step.name} : {step.reason}
                <Show when={step.subComponents.length > 0}>
                  <span> ({step.subComponents.map((sub) => sub.name).join(" → ")})</span>
                </Show>
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

function BackBasketBox(props: {
  readonly basket: BackBasket;
  readonly highlighted: boolean;
}): JSX.Element {
  return (
    <div
      class="mt-2 rounded px-2.5 py-2 border"
      classList={{
        "bg-accent/15 border-accent/60": props.highlighted,
        "bg-base-100/60 border-base-300/60": !props.highlighted,
      }}
    >
      <div class="flex items-center justify-between text-[11px] tabular-nums">
        <span class="font-semibold text-accent">
          Panier ({formatGold(props.basket.startingGold)}){props.highlighted ? " • BACK" : ""}
        </span>
        <span class="text-base-content/65">
          {props.basket.freeSlotsBefore} → {props.basket.freeSlotsAfter} slots
        </span>
      </div>
      <Show
        when={props.basket.items.length > 0}
        fallback={
          <p class="mt-1 text-xs text-base-content/60">
            Pas encore assez d&apos;or pour un composant utile.
          </p>
        }
      >
        <div class="mt-1 flex flex-wrap items-center gap-1.5 text-xs">
          <For each={props.basket.items}>
            {(buy) => (
              <span class="badge badge-accent badge-sm font-semibold tabular-nums">
                {buy.name} ({formatGold(buy.cost)})
              </span>
            )}
          </For>
          <span class="text-[11px] text-base-content/65 tabular-nums">
            reste {formatGold(props.basket.remainingGold)}
          </span>
        </div>
      </Show>
    </div>
  );
}

function DecisionBody(props: {
  readonly decision: MatchDecision;
  readonly activeTargetId: number | null;
  readonly targetItemId: number | null;
  readonly showDetails: boolean;
  readonly highlightedBack: boolean;
  readonly onSelectTarget: (itemId: number | null) => void;
  readonly onQuickAction: () => void;
}): JSX.Element {
  return (
    <>
      <SittingBanner items={props.decision.itemization.sittingComponents} />
      <div class="mt-2 space-y-1">
        <For each={props.decision.itemization.recommendedItems.slice(0, 3)}>
          {(item, idx) => (
            <ItemCandidateRow
              item={item}
              rank={idx() + 1}
              selected={props.activeTargetId === item.itemId}
              showDetails={props.showDetails}
              onSelect={() => {
                props.onSelectTarget(props.targetItemId === item.itemId ? null : item.itemId);
                props.onQuickAction();
              }}
            />
          )}
        </For>
      </div>
      <Show when={props.decision.itemization.bootsRecommendation}>
        {(boots) => (
          <div class="mt-1.5 flex items-center justify-between text-[11px] text-base-content/80">
            <span>
              Bottes : <strong>{boots().name}</strong> ({boots().shortReason})
            </span>
            <span class="tabular-nums text-accent">{formatGold(boots().remainingCost)}</span>
          </div>
        )}
      </Show>
      <Show when={props.decision.componentOrder}>
        {(order) => <ComponentChain order={order()} showDetails={props.showDetails} />}
      </Show>
      <Show when={props.decision.backBasket}>
        {(basket) => <BackBasketBox basket={basket()} highlighted={props.highlightedBack} />}
      </Show>
    </>
  );
}

export function ItemAdvisorWidget(props: ItemAdvisorWidgetProps): JSX.Element {
  const [hovered, setHovered] = createSignal(false);
  const showDetails = (): boolean => props.interactive || hovered();
  const activeTargetId = (): number | null =>
    props.targetItemId ?? props.decision?.componentOrder?.targetItemId ?? null;

  return (
    <section
      class="scio-surface rounded-box p-3"
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
    >
      <div class="flex flex-wrap items-center justify-between gap-1.5">
        <div class="flex items-center gap-1.5">
          <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
            Build • {props.game.activeChampion}
          </span>
          <Show when={props.decision}>
            {(dec) => (
              <span class="badge badge-primary badge-xs">
                {formatSlotLabel(dec().itemization.targetSlot)}
              </span>
            )}
          </Show>
        </div>
        <SkillReminder
          priority={props.decision?.skillPriority ?? []}
          order={props.decision?.skillOrder ?? []}
        />
      </div>

      <Show
        when={props.decision}
        fallback={
          <p class="mt-2 text-xs text-base-content/65 tabular-nums">
            Calcul des recommandations ({formatGold(props.game.currentGold)})…
          </p>
        }
      >
        {(dec) => (
          <DecisionBody
            decision={dec()}
            activeTargetId={activeTargetId()}
            targetItemId={props.targetItemId}
            showDetails={showDetails()}
            highlightedBack={props.game.atFountain || props.game.isDead}
            onSelectTarget={props.onSelectTarget}
            onQuickAction={props.onQuickAction}
          />
        )}
      </Show>
    </section>
  );
}
