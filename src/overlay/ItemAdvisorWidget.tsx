import { For, Show, type JSX } from "solid-js";

import { activePage, formatGold, formatWinRate, localOwnedIds, pageSlots } from "../shared/format";
import { Gold } from "../shared/Gold";
import { Icon } from "../shared/Icon";
import { ItemIcon } from "../shared/ItemIcon";
import type { BuildPage, InGameState, MatchDecision, ScoredItemRecommendation } from "../shared/types";
import { AiIndicativeFooter, type ItemAdvisorAiProps } from "./ItemAdvisorAi";
import { BackBasketRow, ComponentChain, SellRow, SittingHint } from "./ItemAdvisorRows";
import { HoverPanel } from "./OverlayLayoutChrome";

export type { ItemAdvisorAiProps } from "./ItemAdvisorAi";

const GENERIC_REASON_PREFIX = "Suite du build ";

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

function situationalReason(reason: string): string | null {
  return reason.length === 0 || reason.startsWith(GENERIC_REASON_PREFIX) ? null : reason;
}

function resolveTarget(decision: MatchDecision, activeId: number | null): TargetInfo | null {
  const { recommendedItems, bootsCandidates } = decision.itemization;
  const boots = bootsCandidates.find((item) => item.itemId === activeId);
  const scored = boots ?? recommendedItems.find((item) => item.itemId === activeId) ?? (activeId === null ? recommendedItems[0] : undefined);
  if (scored !== undefined) {
    return {
      itemId: scored.itemId, name: scored.name, remaining: scored.remainingCost, total: scored.totalGold,
      reason: boots === undefined ? situationalReason(scored.shortReason) : bootsTiming(decision.itemization),
    };
  }
  const order = decision.componentOrder;
  return order === null ? null : { itemId: order.targetItemId, name: order.targetName, remaining: order.totalRemainingCost, total: null, reason: null };
}

function progressRing(highlighted: boolean, owned: boolean): string {
  if (highlighted) { return "ring-1 ring-primary"; }
  return owned ? "opacity-40 ring-1 ring-frame" : "ring-1 ring-frame";
}

function PageProgress(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly owned: ReadonlySet<number>;
  readonly targetId: number | null;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSelectTarget: (itemId: number) => void;
}): JSX.Element {
  return (
    <Show when={activePage(props.pages, props.activeId)}>
      {(page) => (
        <div class="space-y-1">
          <div class="flex items-center gap-1">
            <For each={pageSlots(page())}>
              {(slot) => (
                <Show when={slot}>
                  {(filled) => (
                    <button type="button" title={`${filled().item.name} (clic : viser cet item)`} onClick={() => { props.onSelectTarget(filled().item.id); }}>
                      <ItemIcon focusable={false} id={filled().item.id} name={filled().item.name} size={22} class={progressRing(filled().item.id === props.targetId, props.owned.has(filled().item.id))} />
                    </button>
                  )}
                </Show>
              )}
            </For>
          </div>
          <Show when={props.pages.length > 1}>
            <div class="flex flex-wrap gap-1" role="tablist">
              <For each={props.pages}>
                {(candidate) => (
                  <button
                    type="button" role="tab" aria-selected={candidate.id === page().id}
                    class="rounded-sm px-1 py-0.5 text-[10px] font-semibold"
                    classList={{ "bg-accent/25 text-accent": candidate.id === page().id, "bg-base-content/10 text-base-content/70": candidate.id !== page().id }}
                    onClick={() => { props.onSelectPage(candidate.id); }}
                  >
                    {candidate.name}
                  </button>
                )}
              </For>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}

function SkillUpHint(props: { readonly skill: string }): JSX.Element {
  return <span class="flex items-center gap-1"><span class="scio-label">Monter</span><span class="scio-keycap">{props.skill}</span></span>;
}

function TargetRow(props: { readonly target: TargetInfo; readonly skillUp: string | null }): JSX.Element {
  const progress = (): number | null => {
    const total = props.target.total;
    return total === null || total <= 0 ? null : Math.min(100, Math.max(0, ((total - props.target.remaining) / total) * 100));
  };
  const missing = (): boolean => props.target.remaining > 0 && props.target.remaining !== props.target.total;
  return (
    <div class="flex items-start gap-2" title={`Objectif : ${props.target.name} — ${formatGold(props.target.remaining)} manquants`}>
      <ItemIcon id={props.target.itemId} name={props.target.name} size={32} radius={4} class="ring-1 ring-base-content/30" />
      <div class="min-w-0 flex-1 space-y-1">
        <div class="flex items-baseline gap-2 leading-4">
          <span class="line-clamp-2 text-[12px] font-semibold">{props.target.name}</span>
          <Show when={props.target.total}>
            {(total) => <Gold amount={total()} role="price" class="ml-auto shrink-0 text-[12px] font-semibold" />}
          </Show>
        </div>
        <Show when={props.target.reason}>{(reason) => <p class="line-clamp-2 text-[12px] leading-4 text-muted">{reason()}</p>}</Show>
        <Show when={props.skillUp}>{(key) => <SkillUpHint skill={key()} />}</Show>
        <Show when={missing()}>
          <div class="flex items-center gap-2">
            <Show when={progress() !== null}>
              <div class="h-1 flex-1 overflow-hidden rounded-full bg-base-content/10">
                <div class="h-full rounded-full bg-gold transition-[width] duration-500" style={{ width: `${String(progress() ?? 0)}%` }} />
              </div>
            </Show>
            <span class="ml-auto flex shrink-0 items-baseline gap-1">
              <span class="scio-label">Manque</span>
              <Gold amount={props.target.remaining} role="missing" class="text-[12px] font-semibold" />
            </span>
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
    <div class="space-y-2">
      <Show
        when={resolveTarget(props.decision, props.decision.targetItemId)}
        fallback={<Show when={props.decision.skillUp}>{(key) => <SkillUpHint skill={key()} />}</Show>}
      >
        {(target) => <TargetRow target={target()} skillUp={props.decision.skillUp} />}
      </Show>
      <Show when={props.decision.itemization.sellAdvice}>{(sale) => <SellRow sale={sale()} />}</Show>
      <Show when={props.showDetails || props.highlightedBack || props.decision.backWindow !== null ? props.decision.backBasket : null}>
        {(basket) => <BackBasketRow basket={basket()} sitting={props.decision.itemization.sittingComponents} window={props.decision.backWindow} highlighted={props.highlightedBack} />}
      </Show>
      <Show when={props.showDetails}>
        <HoverPanel
          class="w-full space-y-2"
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
                  <div class="flex items-center gap-2" title={`${boots().name} — ${boots().shortReason}`}>
                    <ItemIcon id={boots().itemId} name={boots().name} size={20} class={props.decision.itemization.bootsDue ? "ring-1 ring-primary" : "opacity-70 ring-1 ring-frame"} />
                    <span class={`truncate text-[10px] ${props.decision.itemization.bootsDue ? "font-semibold text-primary" : "text-base-content/70"}`}>
                      {bootsTiming(props.decision.itemization)}
                    </span>
                  </div>
                )}
              </Show>
              <Show when={props.decision.itemization.combatSummary}>
                {(summary) => (
                  <p class="flex gap-2 text-[10px]" title="Gain réel estimé sur les résistances et PV de cette partie">
                    <span class="scio-label">Simu</span>
                    <span>{summary()}</span>
                  </p>
                )}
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
                  <span class="ml-auto flex items-center text-[10px] font-semibold" title="Priorité de montée des sorts">
                    <For each={props.decision.skillPriority}>
                      {(key, idx) => (<><Show when={idx() > 0}><Icon name="chevronRight" size={10} class="text-muted" /></Show>{key}</>)}
                    </For>
                  </span>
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
    <section class="scio-surface relative w-62 rounded-box p-2">
      <Show when={props.decision} fallback={<p class="text-[12px] text-muted">Calcul… <Gold amount={props.game.currentGold} role="balance" /></p>}>
        {(dec) => (
          <DecisionBody
            decision={dec()} ai={props.ai} owned={localOwnedIds(props.game)} showDetails={props.expanded}
            highlightedBack={props.game.atFountain || props.game.isDead || (props.decision?.spikeReady === true && !props.game.inCombat)}
            onSelectTarget={props.onSelectTarget} onSelectPage={props.onSelectPage} onQuickAction={props.onQuickAction}
          />
        )}
      </Show>
    </section>
  );
}
