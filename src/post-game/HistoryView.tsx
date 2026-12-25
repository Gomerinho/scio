import { Match, Switch, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import type { Memory } from "../shared/memory";
import type { AppConfig, AppPhase } from "../shared/types";
import { EmptyGames, EmptyProgress } from "./EmptyHistory";
import { GamesView } from "./GamesView";
import { ProfilesView } from "./ProfilesView";
import { ProgressView } from "./ProgressView";
import { gamesOf } from "./RateChart";
import { TabState } from "./StateCard";

export type HistoryTab = "games" | "progress" | "profiles";

export function HistoryView(props: {
  readonly memory: Memory;
  readonly config: AppConfig;
  readonly phase: AppPhase;
  readonly tab: HistoryTab;
  readonly onOpenDebrief: (matchId: number) => void;
}): JSX.Element {
  const clientOpen = (): boolean => props.phase !== "idle";
  const champion = (): string | null =>
    props.memory.selected()?.record.champion ?? props.memory.matches()[0]?.champion ?? poolChampions(props.config.championPool)[0] ?? null;
  const countedGames = (): number => gamesOf(props.memory.stats().rift.champions) + gamesOf(props.memory.stats().aram.champions);
  return (
    <div class="tabular-nums">
      <Switch>
        <Match when={props.tab === "games"}>
          <TabState
            state={props.memory.gamesState()} empty={props.memory.matches().length === 0} champion={champion()}
            failedTitle="Tes parties n'ont pas pu être lues" onRetry={props.memory.reload}
            whenEmpty={() => <EmptyGames phase={props.phase} />}
          >
            {() => <GamesView memory={props.memory} config={props.config} champion={champion()} />}
          </TabState>
        </Match>
        <Match when={props.tab === "progress"}>
          <TabState
            state={props.memory.statsState()} empty={countedGames() === 0} champion={champion()}
            failedTitle="Tes statistiques n'ont pas pu être lues" onRetry={props.memory.reload}
            whenEmpty={() => <EmptyProgress memory={props.memory} clientOpen={clientOpen()} />}
          >
            {() => <ProgressView memory={props.memory} clientOpen={clientOpen()} champion={champion()} onOpenDebrief={props.onOpenDebrief} />}
          </TabState>
        </Match>
        <Match when={props.tab === "profiles"}>
          <ProfilesView memory={props.memory} clientOpen={clientOpen()} champion={champion()} onOpenDebrief={props.onOpenDebrief} />
        </Match>
      </Switch>
    </div>
  );
}
