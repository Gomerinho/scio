import { createResource, For, Show, type Accessor, type JSX } from "solid-js";

import { formatPickRate, formatWinRate } from "../shared/format";
import { fetchAugmentRanking } from "../shared/ipc";
import type { AugmentSynergy, InGameState, MayhemAugmentSnapshot } from "../shared/types";
import { HoverPanel } from "./OverlayLayoutChrome";
import { AugmentIcon, formatScore, rarityLabel, scoreClass } from "./MayhemParts";

const OVERLAY_TOP_SIZE = 5;

export function createAugmentRanking(game: () => InGameState | null): Accessor<readonly AugmentSynergy[]> {
  const [ranking] = createResource(
    () => {
      const active = game();
      return active?.mayhem ? `${active.activeChampion}#${active.mayhem.offeredAugments.map((aug) => aug.id).join(",")}` : null;
    },
    () => fetchAugmentRanking().catch((): readonly AugmentSynergy[] => []),
    { initialValue: [] },
  );
  return ranking;
}

function rankedOnly(synergies: readonly AugmentSynergy[]): readonly AugmentSynergy[] {
  const measured = synergies.filter((syn) => syn.winRate !== null);
  return measured.length > 0 ? measured : synergies;
}

function synergyRarity(syn: AugmentSynergy): string {
  return syn.rarity === null ? syn.tier : rarityLabel(syn.rarity);
}

function RankingRow(props: { readonly synergy: AugmentSynergy; readonly rank: number; readonly iconSize: number }): JSX.Element {
  return (
    <div class="flex items-center gap-2 px-1 py-1" title={`${props.synergy.name} : ${props.synergy.reason}`}>
      <span class="w-6 shrink-0 text-right text-[10px] font-semibold text-muted tabular-nums">{props.rank}</span>
      <AugmentIcon
        augment={{ id: props.synergy.apiName, name: props.synergy.name, tier: synergyRarity(props.synergy) }}
        size={props.iconSize}
      />
      <span class="min-w-0 flex-1 truncate text-[12px] font-semibold">{props.synergy.name}</span>
      <Show when={props.synergy.winRate}>
        {(wr) => (
          <span class="shrink-0 text-[10px] text-base-content/70 tabular-nums" title={`${formatPickRate(props.synergy.pickRate / 100)} joué`}>
            {formatWinRate(wr())} WR
          </span>
        )}
      </Show>
      <span class={`w-11 shrink-0 text-right text-[10px] font-semibold tabular-nums ${scoreClass(props.synergy.synergyScore)}`}>
        {props.synergy.tier} {formatScore(props.synergy.synergyScore)}
      </span>
    </div>
  );
}

export function TopOfferedRarity(props: {
  readonly synergies: readonly AugmentSynergy[];
  readonly offered: readonly MayhemAugmentSnapshot[];
  readonly picked: readonly MayhemAugmentSnapshot[];
}): JSX.Element {
  const rarity = (): string => props.offered.find((aug) => aug.tier.length > 0)?.tier ?? "";
  const top = (): readonly AugmentSynergy[] =>
    rankedOnly(props.synergies)
      .filter((syn) => synergyRarity(syn) === rarity() && !props.picked.some((aug) => aug.id === syn.apiName))
      .slice(0, OVERLAY_TOP_SIZE);

  return (
    <Show when={top().length > 0}>
      <HoverPanel
        class="w-full"
        renderBody={() => (
          <>
            <span class="scio-label">Meilleures en {rarity()} pour ton champion</span>
            <For each={top()}>{(syn, idx) => <RankingRow synergy={syn} rank={syn.rank ?? idx() + 1} iconSize={20} />}</For>
          </>
        )}
      />
    </Show>
  );
}
