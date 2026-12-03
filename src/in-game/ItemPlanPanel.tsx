import { For, Show, type JSX } from "solid-js";

import { sellTiming } from "../overlay/ItemAdvisorRows";
import { bootsTiming, resolveTarget, type TargetInfo } from "../overlay/ItemAdvisorWidget";
import { formatGold, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl } from "../shared/icons";
import type { MatchDecision, ScoredItemRecommendation, SellAdvice } from "../shared/types";
import { Meter, PanelHeader } from "./Panel";

function TargetCard(props: { readonly target: TargetInfo; readonly reason: string | null }): JSX.Element {
  const total = (): number => props.target.total ?? 0;

  return (
    <div class="space-y-2 px-4 py-3">
      <div class="flex items-center gap-3">
        <GameIcon src={itemIconUrl(props.target.itemId)} label={props.target.name} size={44} class="ring-1 ring-primary" />
        <div class="min-w-0 flex-1">
          <div class="truncate font-semibold">{props.target.name}</div>
          <div class="text-xs text-muted tabular-nums">
            Il manque <span class="font-semibold text-gold">{formatGold(props.target.remaining)}</span>
            {total() > 0 ? ` sur ${formatGold(total())}` : ""}
          </div>
        </div>
      </div>
      <Show when={total() > 0}>
        <Meter ratio={(total() - props.target.remaining) / total()} tone="bg-primary" />
      </Show>
      <Show when={props.reason}>{(reason) => <p class="text-[13px] leading-relaxed text-base-content/75">{reason()}</p>}</Show>
    </div>
  );
}

function OptionRow(props: {
  readonly item: ScoredItemRecommendation;
  readonly rank: number;
  readonly active: boolean;
  readonly onSelect: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left hover:bg-base-300/60"
      classList={{ "bg-primary/10 ring-1 ring-primary/50": props.active }}
      title={props.item.detailedReason}
      onClick={() => { props.onSelect(); }}
    >
      <span class="w-3 text-xs font-bold text-muted tabular-nums">{props.rank + 1}</span>
      <GameIcon src={itemIconUrl(props.item.itemId)} label={props.item.name} size={28} />
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline gap-2">
          <span class="truncate text-[13px] font-semibold">{props.item.name}</span>
          <span class="ml-auto shrink-0 text-[11px] text-gold tabular-nums">{formatGold(props.item.remainingCost)}</span>
        </div>
        <div class="flex items-baseline gap-2 text-[11px] text-base-content/60">
          <span class="truncate">{props.item.shortReason}</span>
          <Show when={props.item.slotWinRate}>
            {(wr) => <span class="ml-auto shrink-0 tabular-nums" title="Win rate à ce slot">WR {formatWinRate(wr())}</span>}
          </Show>
        </div>
      </div>
    </button>
  );
}

function BootsRow(props: {
  readonly boots: readonly ScoredItemRecommendation[];
  readonly bestId: number | null;
  readonly timing: string;
}): JSX.Element {
  return (
    <Show when={props.boots.length > 0}>
      <div class="space-y-1.5 border-t border-line px-4 py-3">
        <h3 class="scio-label">Bottes</h3>
        <p class="text-xs font-semibold text-primary">{props.timing}</p>
        <For each={props.boots}>
          {(boots) => (
            <div class="flex items-center gap-2 text-xs" classList={{ "opacity-60": boots.itemId !== props.bestId }}>
              <GameIcon src={itemIconUrl(boots.itemId)} label={boots.name} size={22} class={boots.itemId === props.bestId ? "ring-1 ring-primary" : ""} />
              <span class="font-semibold">{boots.name}</span>
              <span class="truncate text-base-content/60">{boots.shortReason}</span>
            </div>
          )}
        </For>
      </div>
    </Show>
  );
}

function SellCard(props: { readonly sale: SellAdvice }): JSX.Element {
  return (
    <div class="flex items-center gap-2.5 border-t border-line px-4 py-3">
      <GameIcon src={itemIconUrl(props.sale.itemId)} label={props.sale.name} size={28} class="ring-1 ring-error/70" />
      <Show when={props.sale.replacement}>
        {(next) => (
          <>
            <span class="text-muted">›</span>
            <GameIcon src={itemIconUrl(next().itemId)} label={next().name} size={28} class="ring-1 ring-success/70" />
          </>
        )}
      </Show>
      <div class="min-w-0 flex-1">
        <div class="text-[13px] font-semibold">
          Vends {props.sale.name}
          <Show when={props.sale.replacement}>{(next) => <> pour {next().name}</>}</Show>
          <span class="font-normal text-gold tabular-nums"> · {sellTiming(props.sale)}</span>
        </div>
        <p class="text-[11px] text-base-content/60">{props.sale.reason}</p>
      </div>
    </div>
  );
}

function replacementNote(decision: MatchDecision, first: ScoredItemRecommendation): string | null {
  const planned = decision.itemization.plannedItem;
  if (planned === null || planned.itemId === first.itemId) {
    return null;
  }
  const pageName = decision.buildPages.find((page) => page.id === decision.activePageId)?.name ?? "ta page";
  return `À la place de ${planned.name} prévu dans ${pageName} : ${first.shortReason}`;
}

function targetNote(decision: MatchDecision, target: TargetInfo): string | null {
  const { recommendedItems, bootsCandidates } = decision.itemization;
  const first = recommendedItems[0];
  if (first === undefined) {
    return null;
  }
  if (bootsCandidates.some((boots) => boots.itemId === target.itemId)) {
    return `Bottes maintenant, puis ${first.name}`;
  }
  return first.itemId === target.itemId ? replacementNote(decision, first) : null;
}

export function ItemPlanPanel(props: {
  readonly decision: MatchDecision;
  readonly onSelect: (itemId: number) => void;
}): JSX.Element {
  const items = (): readonly ScoredItemRecommendation[] => props.decision.itemization.recommendedItems;
  const target = (): TargetInfo | null => resolveTarget(props.decision, props.decision.targetItemId);
  const note = (): string | null => {
    const info = target();
    return info === null ? null : targetNote(props.decision, info);
  };

  return (
    <section class="scio-panel">
      <PanelHeader title="Prochain item" aside={() => <span class="truncate">Clique une option</span>} />
      <Show when={target()} fallback={<p class="px-4 py-3 text-sm text-muted">Build complet.</p>}>
        {(info) => (
          <TargetCard target={info()} reason={items().find((item) => item.itemId === info().itemId)?.detailedReason ?? info().reason} />
        )}
      </Show>
      <Show when={note()}>{(text) => <p class="px-4 pb-3 text-xs text-primary">{text()}</p>}</Show>
      <Show when={props.decision.itemization.combatSummary}>
        {(summary) => (
          <p class="px-4 pb-3 text-xs text-base-content/70" title="Gain réel estimé sur les résistances et PV de cette partie">
            Simu · {summary()}
          </p>
        )}
      </Show>
      <Show when={props.decision.itemization.sellAdvice}>{(sale) => <SellCard sale={sale()} />}</Show>
      <div class="space-y-0.5 border-t border-line px-2 py-2">
        <For each={items()}>
          {(item, idx) => (
            <OptionRow
              item={item}
              rank={idx()}
              active={item.itemId === target()?.itemId}
              onSelect={() => { props.onSelect(item.itemId); }}
            />
          )}
        </For>
      </div>
      <BootsRow
        boots={props.decision.itemization.bootsCandidates}
        bestId={props.decision.itemization.bootsRecommendation?.itemId ?? null}
        timing={bootsTiming(props.decision.itemization)}
      />
    </section>
  );
}
