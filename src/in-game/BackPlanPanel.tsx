import { For, Show, type JSX } from "solid-js";

import { formatGold } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl } from "../shared/icons";
import type { BackBasket, ComponentOrderPlan, SittingComponentRecommendation } from "../shared/types";
import { PanelHeader } from "./Panel";

function PurchaseLine(props: {
  readonly itemId: number;
  readonly name: string;
  readonly cost: number;
  readonly reason: string;
  readonly ring?: string;
}): JSX.Element {
  return (
    <div class="flex items-center gap-2.5">
      <GameIcon src={itemIconUrl(props.itemId)} label={props.name} size={28} class={props.ring ?? ""} />
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline gap-2">
          <span class="truncate text-[13px] font-semibold">{props.name}</span>
          <span class="ml-auto shrink-0 text-[11px] text-gold tabular-nums">{formatGold(props.cost)}</span>
        </div>
        <p class="truncate text-[11px] text-base-content/60" title={props.reason}>{props.reason}</p>
      </div>
    </div>
  );
}

function BasketSection(props: { readonly basket: BackBasket; readonly highlighted: boolean }): JSX.Element {
  return (
    <div class="space-y-2 px-4 py-3" classList={{ "bg-gold/10": props.highlighted }}>
      <div class="flex items-baseline gap-2">
        <h3 class="scio-label" classList={{ "text-gold": props.highlighted }}>À acheter maintenant</h3>
        <span class="ml-auto text-[11px] text-muted tabular-nums">
          {formatGold(props.basket.startingGold)} → reste {formatGold(props.basket.remainingGold)}
        </span>
      </div>
      <For each={props.basket.items} fallback={<p class="text-xs text-muted">Pas assez d&apos;or pour un achat utile.</p>}>
        {(buy) => <PurchaseLine itemId={buy.itemId} name={buy.name} cost={buy.cost} reason={buy.reason} />}
      </For>
    </div>
  );
}

function OrderSection(props: { readonly order: ComponentOrderPlan }): JSX.Element {
  return (
    <div class="space-y-2 border-t border-line px-4 py-3">
      <div class="flex items-baseline gap-2">
        <h3 class="scio-label">Ordre des composants</h3>
        <span class="ml-auto text-[11px] text-muted tabular-nums">fusion +{formatGold(props.order.combineCost)}</span>
      </div>
      <For each={props.order.steps}>
        {(step, idx) => (
          <div class="flex items-center gap-2">
            <span class="w-3 text-xs font-bold text-muted tabular-nums">{idx() + 1}</span>
            <div class="min-w-0 flex-1">
              <PurchaseLine itemId={step.itemId} name={step.name} cost={step.remainingCost} reason={step.reason} />
            </div>
          </div>
        )}
      </For>
    </div>
  );
}

function SittingSection(props: { readonly items: readonly SittingComponentRecommendation[] }): JSX.Element {
  return (
    <Show when={props.items.length > 0}>
      <div class="space-y-2 border-t border-line px-4 py-3">
        <h3 class="scio-label" title="Composant à acheter tôt et garder pour répondre à la composition ennemie">
          Composants tampons
        </h3>
        <For each={props.items}>
          {(item) => (
            <PurchaseLine itemId={item.itemId} name={item.name} cost={item.remainingCost} reason={item.shortReason} ring="ring-1 ring-warning/70" />
          )}
        </For>
      </div>
    </Show>
  );
}

export function BackPlanPanel(props: {
  readonly basket: BackBasket | null;
  readonly order: ComponentOrderPlan | null;
  readonly sitting: readonly SittingComponentRecommendation[];
  readonly highlighted: boolean;
}): JSX.Element {
  return (
    <Show when={props.basket !== null || props.order !== null || props.sitting.length > 0}>
      <section class="scio-panel">
        <PanelHeader title="Prochain retour" aside={() => <Show when={props.highlighted}><span class="font-semibold text-gold">Achète maintenant</span></Show>} />
        <Show when={props.basket}>{(basket) => <BasketSection basket={basket()} highlighted={props.highlighted} />}</Show>
        <Show when={props.order}>{(order) => <OrderSection order={order()} />}</Show>
        <SittingSection items={props.sitting.filter((item) => props.basket?.items.some((buy) => buy.itemId === item.itemId) !== true)} />
      </section>
    </Show>
  );
}
