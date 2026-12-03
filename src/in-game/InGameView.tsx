import { Show, type JSX } from "solid-js";

import type { ItemAdvisorAiProps } from "../overlay/ItemAdvisorAi";
import { OverlayGuide } from "../overlay/OverlayGuide";
import { OpeningMatchupNote } from "../shared/MatchupNote";
import type { InGameState, MatchDecision } from "../shared/types";
import { DecisionColumn } from "./DecisionColumn";
import { MatchHeader } from "./MatchHeader";
import { MayhemRanking, MayhemSection } from "./MayhemSection";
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
  return (
    <div class="flex h-full flex-col gap-3.5 [&>*:not(:last-child)]:shrink-0">
      <OpeningMatchupNote game={props.game} decision={props.decision} />
      <MatchHeader game={props.game} decision={props.decision} />
      <MayhemSection game={props.game} decision={props.decision} ai={props.ai} onRerollAugments={props.onRerollAugments} />
      <div class="grid min-h-64 flex-1 grid-rows-[minmax(0,1fr)] gap-3.5 lg:grid-cols-[minmax(0,1fr)_20rem]">
        <div class="min-h-0 min-w-0 space-y-3.5 overflow-y-auto">
          <Scoreboard game={props.game} decision={props.decision} />
          <MayhemRanking game={props.game} />
        </div>
        <div class="min-h-0 min-w-0 space-y-3.5 overflow-y-auto">
          <Show when={props.decision} fallback={<p class="scio-panel px-4 py-6 text-sm text-muted">Calcul des recommandations…</p>}>
            {(decision) => (
              <>
                <DecisionColumn view={props} decision={decision()} />
                <ThreatPanel threat={decision().threat} />
              </>
            )}
          </Show>
          <OverlayGuide />
        </div>
      </div>
    </div>
  );
}
