import { Show, type JSX } from "solid-js";

import type { ItemAdvisorAiProps } from "../overlay/ItemAdvisorAi";
import { AugmentRankingPanel, createAugmentRanking } from "../overlay/AugmentRanking";
import { MayhemWidget } from "../overlay/MayhemWidget";
import { OpeningMatchupNote } from "../shared/MatchupNote";
import type { InGameState, MatchDecision } from "../shared/types";
import { DecisionColumn } from "./DecisionColumn";
import { MatchHeader } from "./MatchHeader";
import { Scoreboard } from "./Scoreboard";
import { ThreatPanel } from "./ThreatPanel";

export interface InGameViewProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
}

export function InGameView(props: InGameViewProps): JSX.Element {
  const ranking = createAugmentRanking(() => props.game);

  return (
    <div class="space-y-4">
      <OpeningMatchupNote game={props.game} decision={props.decision} />
      <MatchHeader game={props.game} decision={props.decision} />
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
      <Show when={props.game.mayhem !== null && ranking().length > 0}>
        <AugmentRankingPanel champion={props.game.activeChampion} synergies={ranking()} />
      </Show>
      <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_22rem]">
        <div class="min-w-0 space-y-4">
          <Scoreboard game={props.game} decision={props.decision} />
          <Show when={props.decision}>{(decision) => <ThreatPanel threat={decision().threat} />}</Show>
        </div>
        <Show when={props.decision} fallback={<p class="scio-panel px-4 py-6 text-sm text-muted">Calcul des recommandations…</p>}>
          {(decision) => <DecisionColumn view={props} decision={decision()} />}
        </Show>
      </div>
    </div>
  );
}
