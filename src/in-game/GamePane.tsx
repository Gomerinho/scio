import type { JSX } from "solid-js";

import type { InGameState, MatchDecision, WinRate } from "../shared/types";
import { BuildList } from "./BuildList";
import { EnemyBand } from "./EnemyBand";
import { LaneOpponent } from "./LaneOpponent";
import { PlayersBlock } from "./PlayersBlock";
import { SkillsBlock } from "./SkillsBlock";

export function GamePane(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision;
  readonly matchups: readonly WinRate[];
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
}): JSX.Element {
  const level = (): number => props.game.players.find((player) => player.isLocalPlayer)?.level ?? 1;
  return (
    <div class="space-y-12">
      <EnemyBand threat={props.decision.threat} counters={props.decision.itemization.enemyCounters} />
      <div class="grid gap-12 xl:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <BuildList game={props.game} decision={props.decision} onSelectItem={props.onSelectTargetItem} onSelectPage={props.onSelectBuildPage} />
        <div class="space-y-12">
          <SkillsBlock ranks={props.game.skillRanks} order={props.decision.skillOrder} level={level()} upcoming={props.decision.upcomingSkills} />
          <LaneOpponent game={props.game} decision={props.decision} matchups={props.matchups} />
        </div>
      </div>
      <PlayersBlock />
    </div>
  );
}
