import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import { Skeleton } from "../shared/Skeleton";
import type { AppConfig } from "../shared/types";
import { GamePortrait } from "./DebriefParts";
import { DebriefDetail } from "./DebriefView";
import { MatchList } from "./MatchList";
import { RecentBand } from "./RecentBand";
import { LoadFailed, RestingPortrait } from "./StateCard";

export function GamesView(props: { readonly memory: Memory; readonly config: AppConfig; readonly champion: string | null }): JSX.Element {
  const [listing, setListing] = createSignal(false);
  return (
    <div class="space-y-8">
      <Show when={props.memory.selected()} fallback={<RestingPortrait champion={props.champion} />}>
        {(debrief) => <GamePortrait record={debrief().record} />}
      </Show>
      <Show
        when={!listing()}
        fallback={<MatchList memory={props.memory} onClose={() => { setListing(false); }} onPick={(matchId) => { setListing(false); void props.memory.select(matchId); }} />}
      >
        <RecentBand memory={props.memory} onList={() => { setListing(true); }} />
        <Show
          when={props.memory.selected()}
          fallback={
            <Show when={props.memory.debriefState() !== "loading"} fallback={<Skeleton />}>
              <LoadFailed title={t("Ce débrief n'a pas pu être lu")} onRetry={props.memory.reload} />
            </Show>
          }
        >
          {(debrief) => <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.config.ai.provider} elo={props.config.eloBracket} />}
        </Show>
      </Show>
    </div>
  );
}
