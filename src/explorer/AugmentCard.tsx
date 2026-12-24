import { createSignal, For, Show, type JSX } from "solid-js";

import { AugmentIcon } from "../overlay/MayhemParts";
import { formatPickRate, formatWinRate, plainList } from "../shared/format";
import { t } from "../shared/i18n";
import type { AugmentEntry, AugmentSynergy } from "../shared/meta-types";
import { SegmentedControl } from "../shared/SegmentedControl";

const AUGMENT_ROWS = 6;

type Rarity = AugmentEntry["rarity"];

const RARITIES: readonly (readonly [Rarity, string])[] = [
  ["prismatic", "Prismatique"],
  ["gold", "Or"],
  ["silver", "Argent"],
];

function AugmentRow(props: { readonly augment: AugmentSynergy; readonly rarityLabel: string }): JSX.Element {
  const detail = (): string => (props.augment.pickRate > 0 ? `${formatPickRate(props.augment.pickRate / 100)} ${t("joué")}` : plainList(props.augment.reason));
  return (
    <li class="grid grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-3">
      <AugmentIcon augment={{ id: String(props.augment.augmentId ?? props.augment.apiName), name: props.augment.name, tier: props.rarityLabel }} size={40} />
      <div class="min-w-0">
        <p class="truncate font-semibold">{props.augment.name}</p>
        <p class="truncate text-xs text-muted empty:hidden">{detail()}</p>
      </div>
      <Show when={props.augment.winRate} fallback={<span />}>
        {(rate) => <span class="whitespace-nowrap"><b class="font-semibold">{formatWinRate(rate())}</b> <span class="text-muted">WR</span></span>}
      </Show>
    </li>
  );
}

export function AugmentCard(props: { readonly augments: readonly AugmentSynergy[]; readonly full?: boolean }): JSX.Element {
  const [rarity, setRarity] = createSignal<Rarity>("prismatic");
  const label = (): string => RARITIES.find(([id]) => id === rarity())?.[1] ?? "";
  const rows = (): readonly AugmentSynergy[] => props.augments.filter((augment) => augment.rarity === rarity()).slice(0, props.full === true ? undefined : AUGMENT_ROWS);
  const title = (): string => {
    const best = rows()[0];
    return best === undefined ? t("Augments") : `${best.name} ${t("est son meilleur augment")}`;
  };
  return (
    <section class="@container">
      <div class="flex flex-wrap items-center gap-3">
        <h2 class="mr-auto text-lg font-semibold">{title()}</h2>
        <SegmentedControl ariaLabel={t("Rareté")} value={rarity()} segments={RARITIES.map(([id, name]) => ({ id, label: t(name) }))} onChange={(next) => { setRarity(next); }} />
      </div>
      <Show when={rows().length > 0} fallback={<p class="mt-1 text-muted">{t("Pas d'augment classé pour cette rareté.")}</p>}>
        <ul class="mt-4 grid gap-x-8 gap-y-3 @min-[600px]:grid-cols-2">
          <For each={rows()}>{(augment) => <AugmentRow augment={augment} rarityLabel={label()} />}</For>
        </ul>
      </Show>
    </section>
  );
}
