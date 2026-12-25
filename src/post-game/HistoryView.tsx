import { createSignal, Match, Show, Switch, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import type { Memory } from "../shared/memory";
import type { AppConfig } from "../shared/types";
import { DebriefDetail } from "./DebriefView";
import { EmptyHistory } from "./EmptyHistory";
import { MatchList } from "./MatchList";
import { ProfilesView } from "./ProfilesView";
import { ProgressView } from "./ProgressView";
import { RecentBand } from "./RecentBand";

export type HistoryTab = "games" | "progress" | "profiles";

export function HistoryView(props: {
  readonly memory: Memory;
  readonly config: AppConfig;
  readonly tab: HistoryTab;
  readonly onOpenDebrief: (matchId: number) => void;
  readonly onOpenChampions: () => void;
}): JSX.Element {
  const [listing, setListing] = createSignal(false);
  return (
    <Switch
      fallback={
        <div class="space-y-8">
          <RecentBand memory={props.memory} listing={listing()} onList={(open) => { setListing(open); }} />
          <Show
            when={!listing()}
            fallback={<MatchList memory={props.memory} onPick={(matchId) => { setListing(false); void props.memory.select(matchId); }} />}
          >
            <Show when={props.memory.selected()}>
              {(debrief) => <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.config.ai.provider} elo={props.config.eloBracket} />}
            </Show>
          </Show>
        </div>
      }
    >
      <Match when={props.tab === "profiles"}>
        <ProfilesView memory={props.memory} onOpenDebrief={props.onOpenDebrief} />
      </Match>
      <Match when={props.memory.matches().length === 0}>
        <EmptyHistory champion={poolChampions(props.config.championPool)[0] ?? null} onOpenChampions={props.onOpenChampions} />
      </Match>
      <Match when={props.tab === "progress"}>
        <ProgressView stats={props.memory.stats()} matches={props.memory.matches()} onOpenDebrief={props.onOpenDebrief} />
      </Match>
    </Switch>
  );
}
