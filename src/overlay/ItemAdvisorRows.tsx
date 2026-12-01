import { For, Show, type JSX } from "solid-js";

import { formatCooldown } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl, objectiveIconUrl } from "../shared/icons";
import type { BackWindow } from "../shared/decision-types";
import type { BackBasket, ComponentOrderPlan, SellAdvice, SittingComponentRecommendation } from "../shared/types";

export function compactGold(amount: number): string {
  return amount.toLocaleString("fr-FR");
}

function RowLabel(props: { readonly children: string }): JSX.Element {
  return <span class="scio-label w-11 shrink-0">{props.children}</span>;
}

export function ComponentChain(props: { readonly order: ComponentOrderPlan; readonly showDetails: boolean }): JSX.Element {
  return (
    <div class="flex items-center gap-1.5">
      <RowLabel>Ordre</RowLabel>
      <For each={props.order.steps}>
        {(step, idx) => (
          <>
            <Show when={idx() > 0}>
              <span class="text-xs text-muted">›</span>
            </Show>
            <div class="flex items-center gap-1" title={`${step.name} — ${step.reason}`}>
              <GameIcon src={itemIconUrl(step.itemId)} label={step.name} size={22} class="ring-1 ring-frame" />
              <Show when={props.showDetails}>
                <span class="text-[10px] text-gold tabular-nums">{compactGold(step.remainingCost)}</span>
              </Show>
            </div>
          </>
        )}
      </For>
      <Show when={props.order.combineCost > 0}>
        <span class="text-xs text-muted">›</span>
        <span class="text-[10px] text-base-content/70 tabular-nums" title="Coût de fusion">
          +{compactGold(props.order.combineCost)}
        </span>
      </Show>
    </div>
  );
}

function BackDeadline(props: { readonly window: BackWindow }): JSX.Element {
  return (
    <span
      class="ml-auto flex items-center gap-1 pl-2 text-[11px] font-bold text-gold tabular-nums"
      title={`Back › ${props.window.itemName} avant ${props.window.objective}`}
    >
      avant
      <img src={objectiveIconUrl(props.window.objective)} alt={props.window.objective} draggable={false} class="h-4 w-4" />
      {formatCooldown(props.window.seconds)}
    </span>
  );
}

export function BackBasketRow(props: {
  readonly basket: BackBasket;
  readonly window: BackWindow | null;
  readonly highlighted: boolean;
}): JSX.Element {
  const highlighted = (): boolean => props.highlighted || props.window !== null;

  return (
    <div
      class="-mx-1.5 flex items-center gap-1.5 rounded-sm px-1.5 py-1"
      classList={{ "bg-gold/10 ring-1 ring-gold/50": highlighted() }}
    >
      <div class="flex w-11 shrink-0 flex-col">
        <span class="scio-label" classList={{ "text-gold": highlighted() }}>Back</span>
        <span class="text-[10px] font-semibold text-gold tabular-nums">{compactGold(props.basket.startingGold)}</span>
      </div>
      <Show
        when={props.basket.items.length > 0}
        fallback={<span class="text-[11px] text-base-content/55">Pas assez d&apos;or</span>}
      >
        <For each={props.basket.items}>
          {(buy) => (
            <div class="flex flex-col items-center" title={`${buy.name} — ${buy.reason}`}>
              <GameIcon
                src={itemIconUrl(buy.itemId)}
                label={buy.name}
                size={24}
                class={buy.itemId === props.window?.itemId ? "ring-2 ring-gold" : "ring-1 ring-frame"}
              />
              <span class="text-[10px] leading-tight text-base-content/80 tabular-nums">{compactGold(buy.cost)}</span>
            </div>
          )}
        </For>
        <Show
          when={props.window}
          fallback={
            <span class="ml-auto pl-2 text-[10px] text-muted tabular-nums" title="Or restant après achat">
              reste {compactGold(props.basket.remainingGold)}
            </span>
          }
        >
          {(window) => <BackDeadline window={window()} />}
        </Show>
      </Show>
    </div>
  );
}

export function SittingHint(props: {
  readonly items: readonly SittingComponentRecommendation[];
  readonly basket: BackBasket | null;
}): JSX.Element {
  const top = (): SittingComponentRecommendation | undefined => {
    const first = props.items[0];
    if (first === undefined || props.basket?.items.some((buy) => buy.itemId === first.itemId) === true) {
      return undefined;
    }
    return first;
  };

  return (
    <Show when={top()}>
      {(sitting) => (
        <div class="flex items-center gap-1.5" title={`Composant tampon : ${sitting().name}`}>
          <RowLabel>Tampon</RowLabel>
          <GameIcon src={itemIconUrl(sitting().itemId)} label={sitting().name} size={22} class="ring-1 ring-warning/70" />
          <span class="truncate text-[11px] text-warning">{sitting().shortReason}</span>
          <span class="ml-auto text-[10px] text-gold tabular-nums">{compactGold(sitting().remainingCost)}</span>
        </div>
      )}
    </Show>
  );
}

export function sellTiming(sale: SellAdvice): string {
  if (sale.replacement === null) {
    return `+${compactGold(sale.sellGold)} et un emplacement libre`;
  }
  return sale.replacement.missingGold > 0
    ? `dans ${compactGold(sale.replacement.missingGold)} or`
    : `échange possible (${compactGold(sale.replacement.netCost)} or)`;
}

export function SellRow(props: { readonly sale: SellAdvice }): JSX.Element {
  return (
    <div class="flex items-center gap-1.5" title={props.sale.reason}>
      <RowLabel>Vente</RowLabel>
      <GameIcon src={itemIconUrl(props.sale.itemId)} label={props.sale.name} size={22} class="ring-1 ring-error/70" />
      <Show when={props.sale.replacement}>
        {(next) => (
          <>
            <span class="text-xs text-muted">›</span>
            <GameIcon src={itemIconUrl(next().itemId)} label={next().name} size={22} class="ring-1 ring-success/70" />
          </>
        )}
      </Show>
      <span class="truncate text-[10px] text-base-content/80">{sellTiming(props.sale)}</span>
    </div>
  );
}
