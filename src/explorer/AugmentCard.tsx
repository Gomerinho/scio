import { createSignal, For, Show, type JSX } from "solid-js";

import { AugmentIcon } from "../overlay/MayhemParts";
import { formatWinRate } from "../shared/format";
import { t } from "../shared/i18n";
import type { AugmentEntry, AugmentSynergy } from "../shared/meta-types";
import { SegmentedControl } from "../shared/SegmentedControl";
import { TierBadge } from "../shared/TierBadge";
import { toTierLetter } from "./champions-model";
import { CardShell } from "./MatchupCard";

const AUGMENT_ROWS = 6;

type Rarity = AugmentEntry["rarity"];

const RARITIES: readonly (readonly [Rarity, string])[] = [
  ["prismatic", "Prismatique"],
  ["gold", "Or"],
  ["silver", "Argent"],
];

function AugmentRow(props: { readonly augment: AugmentSynergy; readonly rarityLabel: string }): JSX.Element {
  const tier = (): ReturnType<typeof toTierLetter> => toTierLetter(props.augment.tier);
  return (
    <div class="grid h-10 grid-cols-[34px_minmax(0,1fr)_auto_22px] items-center gap-2.5 pr-1.5 pl-0.5">
      <AugmentIcon augment={{ id: String(props.augment.augmentId ?? props.augment.apiName), name: props.augment.name, tier: props.rarityLabel }} size={32} />
      <div class="min-w-0 leading-tight">
        <p class="truncate text-[13px] font-semibold">{props.augment.name}</p>
        <Show when={props.augment.reason !== ""}>
          <p class="truncate text-[11.5px] text-muted">{props.augment.reason}</p>
        </Show>
      </div>
      <span class="text-right text-[13px] font-bold whitespace-nowrap tabular-nums">{props.augment.winRate === null ? "" : formatWinRate(props.augment.winRate)}<Show when={props.augment.winRate !== null}> <span class="text-[11px] font-medium text-muted">WR</span></Show></span>
      <span class="flex justify-center"><Show when={tier()}>{(letter) => <TierBadge tier={letter()} size={22} />}</Show></span>
    </div>
  );
}

export function AugmentCard(props: { readonly augments: readonly AugmentSynergy[] }): JSX.Element {
  const [rarity, setRarity] = createSignal<Rarity>("prismatic");
  const label = (): string => RARITIES.find(([id]) => id === rarity())?.[1] ?? "";
  const rows = (): readonly AugmentSynergy[] => props.augments.filter((augment) => augment.rarity === rarity()).slice(0, AUGMENT_ROWS);
  return (
    <CardShell>
      {() => (<>
      <div class="mb-2 flex min-h-8 items-center">
        <SegmentedControl
          dense
          ariaLabel={t("Rareté")}
          value={rarity()}
          segments={RARITIES.map(([id, name]) => ({ id, label: t(name) }))}
          onChange={(next) => { setRarity(next); }}
        />
      </div>
      <Show when={rows().length > 0} fallback={<p class="text-xs text-muted">{t("Pas d'augment classé pour cette rareté.")}</p>}>
        <div class="flex flex-col">
          <For each={rows()}>{(augment) => <AugmentRow augment={augment} rarityLabel={label()} />}</For>
        </div>
      </Show>
      </>)}
    </CardShell>
  );
}
