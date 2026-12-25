import { Index, Show, type JSX } from "solid-js";

import { plainList } from "../shared/format";
import { Gold } from "../shared/Gold";
import { t } from "../shared/i18n";
import { ItemIcon } from "../shared/ItemIcon";
import type { BackBasket, InGameState, MatchDecision, SellAdvice } from "../shared/types";
import { eta, type PricedRow, type Swap } from "./build-rows";

function SwapLine(props: { readonly swap: Swap }): JSX.Element {
  return <p class="text-xs text-muted">{props.swap.replaced ? t("Au lieu de") : t("Avant")} {props.swap.base.name} : {plainList(props.swap.reason)}</p>;
}

function MissingGold(props: { readonly game: InGameState; readonly goldNeeded: number }): JSX.Element {
  const missing = (): number => props.goldNeeded - props.game.currentGold;
  return (
    <p class="text-muted">
      <Show when={missing() > 0} fallback={t("Tu peux le finir maintenant")}>
        {t("Il te manque")} <Gold amount={missing()} role="price" /> <span class="ml-2 tabular-nums">{eta(props.game, props.goldNeeded)}</span>
      </Show>
    </p>
  );
}

const readySale = (sale: SellAdvice | null): SellAdvice | null =>
  sale !== null && (sale.replacement === null || sale.replacement.missingGold === 0) ? sale : null;

function Basket(props: { readonly basket: BackBasket; readonly sale: SellAdvice | null }): JSX.Element {
  return (
    <div class="mt-3 rounded-sm bg-panel px-3 py-2">
      <h3 class="text-muted">
        <Show when={props.basket.items.length > 0} fallback={t("Pas encore de composant à acheter avec tes")}>{t("À acheter avec tes")}</Show>{" "}
        <Gold amount={props.basket.startingGold} role="price" class="font-semibold" />
      </h3>
      <Show when={readySale(props.sale)}>
        {(sale) => <p class="mt-1 text-xs">{t("Vends d'abord")} {sale().name} <Gold amount={sale().sellGold} role="price" /></p>}
      </Show>
      <ul class="mt-2 grid grid-cols-3 gap-2 empty:hidden">
        <Index each={props.basket.items}>
          {(buy) => (
            <li class="flex min-w-0 items-center gap-2 text-xs">
              <ItemIcon id={buy().itemId} name={buy().name} size={32} radius={4} />
              <span class="min-w-0">
                <span class="block leading-4 font-semibold">{buy().name}</span>
                <Gold amount={buy().cost} role="price" tone="text-muted" />
              </span>
            </li>
          )}
        </Index>
      </ul>
    </div>
  );
}

export function NextPurchase(props: { readonly game: InGameState; readonly decision: MatchDecision; readonly rows: readonly PricedRow[] }): JSX.Element {
  const target = (): PricedRow | undefined => props.rows.find((row) => row.isTarget);
  return (
    <section>
      <Show
        when={target()}
        fallback={
          <>
            <h2 class="text-lg font-semibold">{props.rows.length === 0 ? t("Ton build") : t("Ton build est complet")}</h2>
            <Show when={props.rows.length === 0}><p class="mt-1 text-muted">{t("Aucune page de build pour ce champion.")}</p></Show>
          </>
        }
      >
        {(row) => (
          <div class="flex items-center gap-4">
            <ItemIcon id={row().item.id} name={row().item.name} size={56} radius={4} />
            <div class="min-w-0">
              <h2 class="text-lg leading-6 font-semibold">{t("Prochain achat :")} {row().item.name}</h2>
              <MissingGold game={props.game} goldNeeded={row().goldNeeded} />
              <Show when={row().swap}>{(swap) => <SwapLine swap={swap()} />}</Show>
            </div>
          </div>
        )}
      </Show>
      <Show when={props.decision.backBasket}>{(basket) => <Basket basket={basket()} sale={props.decision.itemization.sellAdvice} />}</Show>
    </section>
  );
}
