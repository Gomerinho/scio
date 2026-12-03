import { Show, type JSX } from "solid-js";

import { BuildPageBoard, localOwnedIds } from "../shared/BuildPageBoard";
import type { MatchDecision } from "../shared/types";
import { AiCoachPanel } from "./AiCoachPanel";
import { BackPlanPanel } from "./BackPlanPanel";
import { PanelHeader } from "./Panel";
import type { InGameViewProps } from "./InGameView";
import { ItemPlanPanel } from "./ItemPlanPanel";
import { SkillOrderPanel } from "./SkillOrderPanel";

export function DecisionColumn(props: { readonly view: InGameViewProps; readonly decision: MatchDecision }): JSX.Element {
  return (
    <div class="space-y-3.5">
      <Show when={props.decision.buildPages.length > 0}>
        <section class="scio-panel">
          <PanelHeader title="Ton build" aside={() => <span class="truncate">Clique un item pour le viser</span>} />
          <div class="px-3 py-3">
            <BuildPageBoard
              pages={props.decision.buildPages}
              activeId={props.decision.activePageId}
              owned={localOwnedIds(props.view.game)}
              targetId={props.decision.targetItemId}
              onSelectPage={props.view.onSelectBuildPage}
              onSelectItem={props.view.onSelectTargetItem}
            />
          </div>
        </section>
      </Show>
      <ItemPlanPanel decision={props.decision} onSelect={props.view.onSelectTargetItem} />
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
