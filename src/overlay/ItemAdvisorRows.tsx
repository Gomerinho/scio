import { For, Show, type JSX } from "solid-js";

import { formatCooldown } from "../shared/format";
import { Gold } from "../shared/Gold";
import { Icon } from "../shared/Icon";
import { objectiveIconUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type { BackBasket, BackWindow, ComponentOrderPlan, SellAdvice, SittingComponentKind, SittingComponentRecommendation } from "../shared/types";

const SITTING_LABELS: Readonly<Record<SittingComponentKind, string>> = {
  antiHeal: "Anti-soin", quicksilverSash: "Purge", hexdrinker: "Anti-AP", seekersArmguard: "Anti-AD", earlyMana: "Mana",
};

function RowLabel(props: { readonly children: string }): JSX.Element {
  return <span class="scio-label w-12 shrink-0">{props.children}</span>;
}

export function ComponentChain(props: { readonly order: ComponentOrderPlan; readonly showDetails: boolean }): JSX.Element {
  return (
    <div class="flex items-center gap-1" title="Ordre d'achat des composants">
      <For each={props.order.steps}>
        {(step, idx) => (
          <>
            <Show when={idx() > 0}><Icon name="chevronRight" size={10} class="text-muted" /></Show>
            <div class="flex items-center gap-1" title={`${step.name} — ${step.reason}`}>
              <ItemIcon id={step.itemId} name={step.name} size={22} class="ring-1 ring-frame" />
              <Show when={props.showDetails}><Gold amount={step.remainingCost} role="price" class="text-[10px]" /></Show>
            </div>
          </>
        )}
      </For>
      <Show when={props.order.combineCost > 0}>
        <Icon name="chevronRight" size={10} class="text-muted" />
        <span class="text-[10px] text-muted tabular-nums" title="Coût de fusion">+<Gold amount={props.order.combineCost} role="price" tone="text-muted" /></span>
      </Show>
    </div>
  );
}

export function BackBasketRow(props: {
  readonly basket: BackBasket;
  readonly sitting: readonly SittingComponentRecommendation[];
  readonly window: BackWindow | null;
  readonly highlighted: boolean;
}): JSX.Element {
  const purpose = (itemId: number): string | null => {
    const match = props.sitting.find((item) => item.itemId === itemId);
    return match === undefined ? null : SITTING_LABELS[match.kind];
  };
  const highlighted = (): boolean => props.highlighted || props.window !== null;
  return (
    <div class="space-y-2">
      <div class="flex items-center gap-1">
        <span class="scio-label transition-colors" classList={{ "text-gold": highlighted() }}>Back</span>
        <Gold amount={props.basket.startingGold} role="balance" class="text-[16px] leading-tight font-semibold" />
        <Show
          when={props.window}
          fallback={
            <Show when={props.basket.items.length > 0}>
              <span class="ml-auto flex items-center gap-1" title="Or restant après achat">
                <span class="scio-label">Reste</span>
                <Gold amount={props.basket.remainingGold} role="balance" class="text-[12px] leading-tight font-semibold" />
              </span>
            </Show>
          }
        >
          {(window) => (
            <span class="ml-auto flex items-center gap-1 text-[12px] font-semibold text-gold tabular-nums" title={`Back, ${window().itemName} avant ${window().objective}`}>
              avant
              <img src={objectiveIconUrl(window().objective)} alt={window().objective} draggable={false} class="h-4 w-4" />
              {formatCooldown(window().seconds)}
            </span>
          )}
        </Show>
      </div>
      <Show when={props.basket.items.length > 0} fallback={<p class="text-[12px] text-muted">Pas assez d&apos;or</p>}>
        <div class="flex flex-wrap items-start gap-x-3 gap-y-2">
          <For each={props.basket.items}>
            {(buy) => (
              <div class="flex flex-col items-center gap-1" title={`${buy.name} — ${buy.reason}`}>
                <ItemIcon id={buy.itemId} name={buy.name} size={28} radius={4} class={buy.itemId === props.window?.itemId ? "ring-2 ring-gold" : "ring-1 ring-frame"} />
                <Gold amount={buy.cost} role="price" class="text-[12px] leading-none font-semibold" />
                <Show when={purpose(buy.itemId)}>{(label) => <span class="text-[12px] leading-none font-semibold text-gold">{label()}</span>}</Show>
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

export function SittingHint(props: { readonly items: readonly SittingComponentRecommendation[]; readonly basket: BackBasket | null }): JSX.Element {
  const top = (): SittingComponentRecommendation | undefined => {
    const first = props.items[0];
    return first === undefined || props.basket?.items.some((buy) => buy.itemId === first.itemId) === true ? undefined : first;
  };
  return (
    <Show when={top()}>
      {(sitting) => (
        <div class="flex items-center gap-2" title={`Composant tampon : ${sitting().name}`}>
          <RowLabel>Tampon</RowLabel>
          <ItemIcon id={sitting().itemId} name={sitting().name} size={22} class="ring-1 ring-frame" />
          <span class="truncate text-[10px] text-base-content/80">{sitting().shortReason}</span>
          <Gold amount={sitting().remainingCost} role="price" class="ml-auto text-[10px]" />
        </div>
      )}
    </Show>
  );
}

function SellTiming(props: { readonly sale: SellAdvice }): JSX.Element {
  return (
    <Show when={props.sale.replacement} fallback={<><Gold amount={props.sale.sellGold} role="diff" /> et un emplacement libre</>}>
      {(next) => (
        <Show when={next().missingGold > 0} fallback={<>échange possible (<Gold amount={next().netCost} role="price" />)</>}>
          dans <Gold amount={next().missingGold} role="missing" />
        </Show>
      )}
    </Show>
  );
}

export function SellRow(props: { readonly sale: SellAdvice }): JSX.Element {
  return (
    <div class="flex items-center gap-2" title={props.sale.reason}>
      <RowLabel>Vente</RowLabel>
      <ItemIcon id={props.sale.itemId} name={props.sale.name} size={22} class="ring-1 ring-error/70" />
      <Show when={props.sale.replacement}>
        {(next) => (<><Icon name="chevronRight" size={10} class="text-muted" /><ItemIcon id={next().itemId} name={next().name} size={22} class="ring-1 ring-success/70" /></>)}
      </Show>
      <span class="min-w-0 text-[12px] leading-4 text-base-content/80"><SellTiming sale={props.sale} /></span>
    </div>
  );
}
