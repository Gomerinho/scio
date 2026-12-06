import { createSignal, Show, type JSX } from "solid-js";

import type { ItemAdvisorAiProps } from "../overlay/ItemAdvisorAi";
import { AugmentRankingPanel, createAugmentRanking, MayhemWidget } from "../overlay/MayhemWidget";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { InGameState, MatchDecision, WinRate } from "../shared/types";
import { BuildList } from "./BuildList";
import { ChampionColumn } from "./ChampionColumn";
import { EnemyBand } from "./EnemyBand";
import { LaneOpponent } from "./LaneOpponent";
import { SkillsBlock } from "./SkillsBlock";

export interface InGameViewProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly matchups: readonly WinRate[];
  readonly ai: ItemAdvisorAiProps;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
}

type InGamePane = "game" | "augments";

function GamePane(props: { readonly view: InGameViewProps; readonly decision: MatchDecision }): JSX.Element {
  const level = (): number => props.view.game.players.find((player) => player.isLocalPlayer)?.level ?? 1;

  return (
    <>
      <EnemyBand threat={props.decision.threat} counters={props.decision.itemization.enemyCounters} />
      <div class="grid border-t border-line lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <section class="pt-5 lg:pr-6">
          <h2 class="scio-label mb-1.5">Ton build</h2>
          <BuildList
            game={props.view.game}
            decision={props.decision}
            onSelectItem={props.view.onSelectTargetItem}
            onSelectPage={props.view.onSelectBuildPage}
          />
        </section>
        <section class="mt-5 border-t border-line pt-5 lg:mt-0 lg:border-t-0 lg:border-l lg:pl-6">
          <h2 class="scio-label mb-3">Compétences</h2>
          <SkillsBlock ranks={props.view.game.skillRanks} order={props.decision.skillOrder} level={level()} upcoming={props.decision.upcomingSkills} />
          <LaneOpponent game={props.view.game} decision={props.decision} matchups={props.view.matchups} />
        </section>
      </div>
    </>
  );
}

export function InGameView(props: InGameViewProps): JSX.Element {
  const [pane, setPane] = createSignal<InGamePane>("game");
  const showAugments = (): boolean => props.game.mayhem !== null && pane() === "augments";
  const ranking = createAugmentRanking(() => props.game);

  return (
    <div class="-mt-3.5 -mr-5 -mb-3.5 -ml-7 grid h-[calc(100%+1.75rem)] grid-cols-[250px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] lg:grid-cols-[330px_minmax(0,1fr)]">
      <ChampionColumn game={props.game} />
      <div class="min-h-0 min-w-0 space-y-3.5 overflow-y-auto pt-5 pr-5 pb-4 pl-[22px]">
        <Show when={props.game.mayhem !== null}>
          <SegmentedControl
            ariaLabel="Vue de la partie"
            segments={[{ id: "game", label: "Partie" }, { id: "augments", label: "Augments" }]}
            value={pane()}
            onChange={(id) => { setPane(id); }}
          />
        </Show>
        <Show
          when={!showAugments()}
          fallback={
            <>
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
            </>
          }
        >
          <Show when={props.decision} fallback={<p class="py-6 text-sm text-muted">Calcul des recommandations…</p>}>
            {(decision) => <GamePane view={props} decision={decision()} />}
          </Show>
        </Show>
      </div>
    </div>
  );
}
