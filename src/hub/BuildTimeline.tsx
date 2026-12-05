import { For, Show, type JSX } from "solid-js";

import { formatGameTime, formatGold } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { itemIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { DeathMark, Purchase } from "../shared/memory-types";

const ICON = 28;
const CLUSTER_SHARE = 0.045;
const TICK_SEC = 300;
const LOUD_DEATH_GOLD = 1500;

interface Placed {
  readonly purchase: Purchase;
  readonly shift: number;
}

function place(purchases: readonly Purchase[], duration: number): readonly Placed[] {
  let lastSec = Number.NEGATIVE_INFINITY;
  let shift = 0;
  return purchases.map((purchase) => {
    shift = (purchase.sec - lastSec) / duration < CLUSTER_SHARE ? shift + 1 : 0;
    lastSec = purchase.sec;
    return { purchase, shift };
  });
}

function PlanMark(props: { readonly recommended: boolean | null }): JSX.Element {
  return (
    <Show when={props.recommended !== null}>
      <span
        class="mt-1 flex size-[15px] items-center justify-center rounded-full"
        classList={{ "bg-base-content/12 text-base-content": props.recommended === true, "border-[1.5px] border-warning text-warning": props.recommended === false }}
        role="img"
        aria-label={props.recommended === true ? t("Dans le plan Scio") : t("Hors plan")}
      >
        <Show when={props.recommended === true} fallback={<span class="text-[11px] leading-none font-bold">≠</span>}>
          <Icon name="check" size={10} />
        </Show>
      </span>
    </Show>
  );
}

export function BuildLegend(): JSX.Element {
  return (
    <span class="flex items-center gap-3.5 text-[11.5px] text-muted">
      <span class="flex items-center gap-1.5"><PlanMark recommended={true} />{t("dans le plan Scio")}</span>
      <span class="flex items-center gap-1.5"><PlanMark recommended={false} />{t("hors plan")}</span>
      <span class="flex items-center gap-1.5"><Icon name="close" size={11} class="text-error" />{t("mort")}</span>
    </span>
  );
}

export function BuildTimeline(props: {
  readonly purchases: readonly Purchase[];
  readonly deaths: readonly DeathMark[];
  readonly durationSec: number;
}): JSX.Element {
  const duration = (): number => Math.max(60, props.durationSec);
  const pct = (sec: number): string => `${String((Math.min(sec, duration()) / duration()) * 100)}%`;
  const ticks = (): readonly number[] =>
    Array.from({ length: Math.floor(duration() / TICK_SEC) }, (_, i) => (i + 1) * TICK_SEC).filter((sec) => sec < duration());

  return (
    <div class="relative mx-1.5 h-[84px]">
      <span class="absolute inset-x-0 top-[40px] h-0.5 rounded-[1px] bg-base-300" />
      <For each={ticks()}>
        {(sec) => (
          <span class="absolute top-[50px] -translate-x-1/2 text-[10.5px] tabular-nums text-muted" style={{ left: pct(sec) }}>
            {String(sec / 60)}
          </span>
        )}
      </For>
      <For each={props.deaths}>
        {(death) => (
          <span
            class="absolute top-[35px] flex -translate-x-1/2 flex-col items-center text-error"
            style={{ left: pct(death.sec) }}
            title={`${t("Mort à")} ${formatGameTime(death.sec)} · ${formatGold(death.gold)}`}
          >
            <Icon name="close" size={11} />
            <Show when={death.gold >= LOUD_DEATH_GOLD}>
              <span class="mt-3 text-[10.5px] whitespace-nowrap tabular-nums">
                {formatGameTime(death.sec)} · {formatGold(death.gold)}
              </span>
            </Show>
          </span>
        )}
      </For>
      <For each={place(props.purchases, duration())}>
        {(placed) => (
          <span
            class="absolute top-1 flex flex-col items-center"
            style={{ left: `calc(${pct(placed.purchase.sec)} - ${String(ICON / 2 - placed.shift * (ICON + 2))}px)` }}
            title={`${placed.purchase.name} · ${formatGameTime(placed.purchase.sec)}`}
          >
            <GameIcon
              src={itemIconUrl(placed.purchase.itemId)}
              label={placed.purchase.name}
              size={ICON}
              class={placed.purchase.recommended === false ? "outline-[1.5px] outline-offset-2 outline-warning outline-dashed" : ""}
            />
            <PlanMark recommended={placed.purchase.recommended} />
          </span>
        )}
      </For>
    </div>
  );
}
