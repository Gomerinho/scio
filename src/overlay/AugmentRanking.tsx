import { createResource, For, Show, type Accessor, type JSX } from "solid-js";

import { formatPickRate, formatWinRate } from "../shared/format";
import { fetchAugmentRanking } from "../shared/ipc";
import type { AugmentSynergy, InGameState, MayhemAugmentSnapshot } from "../shared/types";
import { HoverPanel } from "./HoverPanel";
import { AugmentIcon, rarityLabel, scoreClass } from "./MayhemParts";

const RARITIES = ["prismatic", "gold", "silver"] as const;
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
    <div class="flex items-center gap-2 px-1 py-1" title={`${props.synergy.name} — ${props.synergy.reason}`}>
      <span class="w-6 shrink-0 text-right text-[11px] font-bold text-muted tabular-nums">{props.rank}</span>
      <AugmentIcon
        augment={{ id: props.synergy.apiName, name: props.synergy.name, tier: synergyRarity(props.synergy) }}
        size={props.iconSize}
      />
      <span class="min-w-0 flex-1 truncate text-xs font-semibold">{props.synergy.name}</span>
      <Show when={props.synergy.winRate}>
        {(wr) => (
          <span class="shrink-0 text-[11px] text-base-content/70 tabular-nums" title={`Win rate, ${formatPickRate(props.synergy.pickRate / 100)} des choix`}>
            {formatWinRate(wr())}
          </span>
        )}
      </Show>
      <span class={`w-11 shrink-0 rounded-sm px-1 text-center text-[10px] font-bold leading-4 tabular-nums ${scoreClass(props.synergy.synergyScore)}`}>
        {props.synergy.tier} {props.synergy.synergyScore.toFixed(1)}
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

export function AugmentRankingPanel(props: { readonly champion: string; readonly synergies: readonly AugmentSynergy[] }): JSX.Element {
  const ranked = (): readonly AugmentSynergy[] => rankedOnly(props.synergies);

  return (
    <section class="scio-panel space-y-2 p-4">
      <h2 class="scio-label">Classement des augments pour {props.champion}</h2>
      <div class="grid gap-x-6 gap-y-3 sm:grid-cols-3">
        <For each={RARITIES}>
          {(rarity) => {
            const column = (): readonly AugmentSynergy[] => ranked().filter((syn) => syn.rarity === rarity);
            return (
              <div class="min-w-0">
                <h3 class="border-b border-line pb-1 text-xs font-semibold">
                  {rarityLabel(rarity)} <span class="text-muted tabular-nums">({column().length})</span>
                </h3>
                <div class="max-h-96 overflow-y-auto pr-1">
                  <For each={column()}>{(syn, idx) => <RankingRow synergy={syn} rank={idx() + 1} iconSize={24} />}</For>
                </div>
              </div>
            );
          }}
        </For>
      </div>
      <p class="text-[11px] text-muted">
        Note tirée du win rate avec ton champion, corrigé par le volume de parties. Les augments presque jamais choisies sont masquées.
      </p>
    </section>
  );
}
