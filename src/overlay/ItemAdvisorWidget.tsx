import { For, Show, type JSX } from "solid-js";

import { formatGold, formatWinRate, localOwnedIds } from "../shared/format";
import { ItemIcon } from "../shared/ItemIcon";
import type { InGameState, MatchDecision, ScoredItemRecommendation } from "../shared/types";
import { AiIndicativeFooter, type ItemAdvisorAiProps } from "./ItemAdvisorAi";
import { PageName, PageProgress } from "./ItemAdvisorPage";
import { BackBasketRow, compactGold, ComponentChain, SellRow, SittingHint } from "./ItemAdvisorRows";
import { HoverPanel } from "./OverlayLayoutChrome";

export type { ItemAdvisorAiProps } from "./ItemAdvisorAi";

interface TargetInfo {
  readonly itemId: number;
  readonly name: string;
  readonly remaining: number;
  readonly total: number | null;
  readonly reason: string | null;
}

function bootsTiming(itemization: MatchDecision["itemization"]): string {
  if (itemization.bootsDue) { return "Bottes : à finir maintenant, avant ton 2e item"; }
  return itemization.targetSlot === "slot1"
    ? "Bottes : à finir juste après ton 1er item"
    : "Bottes : à finir dès que l'item en cours est fini";
}

function resolveTarget(decision: MatchDecision, activeId: number | null): TargetInfo | null {
  const { recommendedItems, bootsCandidates } = decision.itemization;
  const boots = bootsCandidates.find((item) => item.itemId === activeId);
  const scored = boots ?? recommendedItems.find((item) => item.itemId === activeId) ?? (activeId === null ? recommendedItems[0] : undefined);
  if (scored !== undefined) {
    return {
      itemId: scored.itemId, name: scored.name, remaining: scored.remainingCost, total: scored.totalGold,
      reason: boots === undefined ? scored.shortReason : bootsTiming(decision.itemization),
    };
  }
  const order = decision.componentOrder;
  return order === null ? null : { itemId: order.targetItemId, name: order.targetName, remaining: order.totalRemainingCost, total: null, reason: null };
}

function TargetRow(props: { readonly target: TargetInfo }): JSX.Element {
  const progress = (): number | null => {
    const total = props.target.total;
    return total === null || total <= 0 ? null : Math.min(100, Math.max(0, ((total - props.target.remaining) / total) * 100));
  };
  return (
    <div class="flex items-center gap-2" title={`Objectif : ${props.target.name} — ${formatGold(props.target.remaining)} manquants`}>
      <ItemIcon id={props.target.itemId} name={props.target.name} size={28} class="ring-1 ring-primary" />
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline gap-2">
          <span class="truncate text-xs font-semibold">{props.target.name}</span>
          <span class="ml-auto shrink-0 text-[11px] font-bold text-gold tabular-nums">{compactGold(props.target.remaining)}</span>
        </div>
        <Show when={props.target.reason}>{(reason) => <p class="truncate text-[10px] text-base-content/70">{reason()}</p>}</Show>
        <Show when={progress() !== null}>
          <div class="mt-1 h-[3px] overflow-hidden rounded-full bg-base-content/15">
            <div class="h-full bg-primary" style={{ width: `${String(progress() ?? 0)}%` }} />
          </div>
        </Show>
      </div>
    </div>
  );
}

function alternativeTooltip(item: ScoredItemRecommendation): string {
  const wr = item.slotWinRate === null ? "" : ` • WR ${formatWinRate(item.slotWinRate)}`;
  return `${item.name} — ${item.shortReason}${wr} (clic : viser cet item)`;
}

function DecisionBody(props: {
  readonly decision: MatchDecision;
  readonly ai: ItemAdvisorAiProps;
  readonly owned: ReadonlySet<number>;
  readonly showDetails: boolean;
  readonly highlightedBack: boolean;
  readonly onSelectTarget: (itemId: number | null) => void;
  readonly onSelectPage: (pageId: string) => void;
  readonly onQuickAction: () => void;
}): JSX.Element {
  const topThree = (): readonly ScoredItemRecommendation[] => props.decision.itemization.recommendedItems.slice(0, 3);
  const pickTarget = (itemId: number): void => { props.onSelectTarget(itemId); props.onQuickAction(); };
  return (
    <div class="space-y-1.5">
      <PageName pages={props.decision.buildPages} activeId={props.decision.activePageId} />
      <Show when={resolveTarget(props.decision, props.decision.targetItemId)}>{(target) => <TargetRow target={target()} />}</Show>
      <Show when={props.decision.itemization.sellAdvice}>{(sale) => <SellRow sale={sale()} />}</Show>
      <Show when={props.showDetails || props.highlightedBack || props.decision.backWindow !== null ? props.decision.backBasket : null}>
        {(basket) => <BackBasketRow basket={basket()} window={props.decision.backWindow} highlighted={props.highlightedBack} />}
      </Show>
      <Show when={props.showDetails}>
        <HoverPanel
          class="w-full space-y-1.5"
          renderBody={() => (
            <>
              <PageProgress
                pages={props.decision.buildPages} activeId={props.decision.activePageId}
                owned={props.owned} targetId={props.decision.targetItemId}
                onSelectPage={props.onSelectPage} onSelectTarget={pickTarget}
              />
              <Show when={props.decision.componentOrder}>{(order) => <ComponentChain order={order()} showDetails />}</Show>
              <SittingHint items={props.decision.itemization.sittingComponents} basket={props.decision.backBasket} />
              <Show when={props.decision.itemization.bootsRecommendation}>
                {(boots) => (
                  <div class="flex items-center gap-1.5" title={`${boots().name} — ${boots().shortReason}`}>
                    <ItemIcon id={boots().itemId} name={boots().name} size={18} class={props.decision.itemization.bootsDue ? "ring-1 ring-primary" : "opacity-70 ring-1 ring-frame"} />
                    <span class={`truncate text-[10px] ${props.decision.itemization.bootsDue ? "font-semibold text-primary" : "text-base-content/70"}`}>
                      {bootsTiming(props.decision.itemization)}
                    </span>
                  </div>
                )}
              </Show>
              <Show when={props.decision.itemization.combatSummary}>
                {(summary) => <p class="text-[10px] text-accent" title="Gain réel estimé sur les résistances et PV de cette partie">Simu · {summary()}</p>}
              </Show>
              <div class="flex items-center gap-1">
                <span class="scio-label mr-1">Autres</span>
                <For each={topThree()}>
                  {(item) => (
                    <button type="button" title={alternativeTooltip(item)} onClick={() => { pickTarget(item.itemId); }}>
                      <ItemIcon focusable={false} id={item.itemId} name={item.name} size={20} class={item.itemId === props.decision.targetItemId ? "ring-1 ring-primary" : "opacity-70 ring-1 ring-frame hover:opacity-100"} />
                    </button>
                  )}
                </For>
                <Show when={props.decision.skillPriority.length > 0}>
                  <span class="ml-auto text-[10px] font-bold tracking-wider text-accent" title="Priorité de montée des sorts">{props.decision.skillPriority.join(" › ")}</span>
                </Show>
              </div>
              <AiIndicativeFooter ai={props.ai} topThree={topThree()} showDetails={props.showDetails} onSelectTarget={props.onSelectTarget} onQuickAction={props.onQuickAction} />
            </>
          )}
        />
      </Show>
    </div>
  );
}

export function ItemAdvisorWidget(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly expanded: boolean;
  readonly onSelectTarget: (itemId: number | null) => void;
  readonly onSelectPage: (pageId: string) => void;
  readonly onQuickAction: () => void;
}): JSX.Element {
  return (
    <section class="scio-surface relative w-56 rounded-box px-2 py-1.5">
      <Show when={props.decision} fallback={<p class="text-xs text-base-content/60 tabular-nums">Calcul… ({formatGold(props.game.currentGold)})</p>}>
        {(dec) => (
          <>
            <Show when={dec().skillUp}>
              {(key) => <span class="absolute -top-2 -right-2 rounded-sm bg-signal px-1 text-[11px] font-bold leading-4 text-signal-ink" title="Point de compétence à dépenser">+{key()}</span>}
            </Show>
            <DecisionBody
              decision={dec()} ai={props.ai} owned={localOwnedIds(props.game)} showDetails={props.expanded}
              highlightedBack={props.game.atFountain || props.game.isDead || (props.decision?.spikeReady === true && !props.game.inCombat)}
              onSelectTarget={props.onSelectTarget} onSelectPage={props.onSelectPage} onQuickAction={props.onQuickAction}
            />
          </>
        )}
      </Show>
    </section>
  );
}
