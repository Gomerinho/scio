import { Show, type JSX } from "solid-js";

import { BuildPending } from "../shared/Skeleton";
import type { InGameState, MatchDecision, WinRate } from "../shared/types";
import { BuildList } from "./BuildList";
import { EnemyBand } from "./EnemyBand";
import { LaneOpponent } from "./LaneOpponent";
import { PlayersBlock } from "./PlayersBlock";
import { SkillsBlock } from "./SkillsBlock";

export function GamePane(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly error: string | null;
  readonly matchups: readonly WinRate[];
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
}): JSX.Element {
  return (
    <Show when={props.decision} fallback={<BuildPending error={props.error} />}>
      {(decision) => (
        <div class="space-y-12">
          <EnemyBand threat={decision().threat} counters={decision().itemization.enemyCounters} />
          <div class="grid gap-12 xl:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
            <BuildList game={props.game} decision={decision()} onSelectItem={props.onSelectTargetItem} onSelectPage={props.onSelectBuildPage} />
            <div class="space-y-12">
              <SkillsBlock upcoming={decision().upcomingSkills} />
              <LaneOpponent game={props.game} decision={decision()} matchups={props.matchups} />
            </div>
          </div>
          <PlayersBlock />
        </div>
      )}
    </Show>
  );
}
