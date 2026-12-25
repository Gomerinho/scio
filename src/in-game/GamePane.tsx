import { createMemo, Show, type JSX } from "solid-js";

import { BuildPending } from "../shared/Skeleton";
import type { InGameState, MatchDecision } from "../shared/types";
import { buildRows, type PricedRow } from "./build-rows";
import { BuildStrip } from "./BuildStrip";
import { BuildSwitch } from "./BuildSwitch";
import { EnemyBand } from "./EnemyBand";
import { NextPurchase } from "./NextPurchase";
import { PlayersBlock } from "./PlayersBlock";
import { SkillsBlock } from "./SkillsBlock";

function Decisions(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
}): JSX.Element {
  const rows = createMemo((): readonly PricedRow[] => buildRows(props.game, props.decision));
  const targetId = (): number | null => rows().find((row) => row.isTarget)?.item.id ?? null;
  return (
    <>
      <EnemyBand threat={props.decision.threat} counters={props.decision.itemization.enemyCounters} targetId={targetId()} />
      <div class="mt-6 grid gap-4 xl:grid-cols-2 xl:gap-12">
        <NextPurchase game={props.game} decision={props.decision} rows={rows()} />
        <div class="space-y-4">
          <SkillsBlock ready={props.decision.skillUp} upcoming={props.decision.upcomingSkills} />
          <BuildStrip game={props.game} rows={rows()} onSelectItem={props.onSelectTargetItem} />
        </div>
      </div>
      <BuildSwitch pages={props.decision.buildPages} activeId={props.decision.activePageId} onSelect={props.onSelectBuildPage} />
    </>
  );
}

export function GamePane(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly error: string | null;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
}): JSX.Element {
  return (
    <Show when={props.decision} fallback={<BuildPending error={props.error} />}>
      {(decision) => (
        <div>
          <Decisions game={props.game} decision={decision()} onSelectTargetItem={props.onSelectTargetItem} onSelectBuildPage={props.onSelectBuildPage} />
          <div class="mt-12"><PlayersBlock /></div>
        </div>
      )}
    </Show>
  );
}
