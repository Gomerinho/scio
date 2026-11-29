import { Show, type JSX } from "solid-js";

import type { MatchDecision } from "../shared/types";
import { AiCoachPanel } from "./AiCoachPanel";
import { BackPlanPanel } from "./BackPlanPanel";
import type { InGameViewProps } from "./InGameView";
import { ItemPlanPanel } from "./ItemPlanPanel";
import { SkillOrderPanel } from "./SkillOrderPanel";

export function DecisionColumn(props: { readonly view: InGameViewProps; readonly decision: MatchDecision }): JSX.Element {
  return (
    <div class="space-y-4">
      <ItemPlanPanel
        decision={props.decision}
        activeId={props.view.targetItemId ?? props.decision.componentOrder?.targetItemId ?? null}
        onSelect={props.view.onSelectTargetItem}
      />
      <BackPlanPanel
        basket={props.decision.backBasket}
        order={props.decision.componentOrder}
        sitting={props.decision.itemization.sittingComponents}
        highlighted={props.view.game.atFountain || props.view.game.isDead}
      />
      <AiCoachPanel ai={props.view.ai} onSelect={props.view.onSelectTargetItem} />
      <Show when={props.decision.skillOrder.length > 0}>
        <SkillOrderPanel
          order={props.decision.skillOrder}
          priority={props.decision.skillPriority}
          level={props.view.game.players.find((player) => player.isLocalPlayer)?.level ?? 0}
        />
      </Show>
    </div>
  );
}
