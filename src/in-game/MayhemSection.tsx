import { Show, type JSX } from "solid-js";

import type { ItemAdvisorAiProps } from "../overlay/ItemAdvisorAi";
import { AugmentRankingPanel, createAugmentRanking } from "../overlay/AugmentRanking";
import { MayhemWidget } from "../overlay/MayhemWidget";
import type { InGameState, MatchDecision } from "../shared/types";

export function MayhemSection(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly onRerollAugments: () => void;
}): JSX.Element {
  return (
    <Show when={props.game.aramModifiers !== null}>
      <MayhemWidget
        game={props.game}
        decision={props.decision}
        aiProvider={props.ai.provider}
        aiPrefsKey={props.ai.prefsKey}
        interactive
        badges={false}
        expanded
        showTopAugments={false}
        onRerollAugments={props.onRerollAugments}
      />
    </Show>
  );
}

export function MayhemRanking(props: { readonly game: InGameState }): JSX.Element {
  const ranking = createAugmentRanking(() => props.game);

  return (
    <Show when={props.game.mayhem !== null && ranking().length > 0}>
      <AugmentRankingPanel champion={props.game.activeChampion} synergies={ranking()} />
    </Show>
  );
}
