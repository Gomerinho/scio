import { Show, type JSX } from "solid-js";

import type { ExploreResult } from "../shared/types";
import { AugmentCard } from "./AugmentCard";
import type { ChampionsState } from "./champions-model";
import { MatchupCard } from "./MatchupCard";

export function Versus(props: {
  readonly data: ExploreResult;
  readonly state: ChampionsState;
  readonly noted: readonly string[];
  readonly onOpenAll: () => void;
}): JSX.Element {
  return (
    <Show when={props.state.mode() === "rift"} fallback={<AugmentCard augments={props.data.augments} />}>
      <MatchupCard
        matchups={props.data.matchups} base={props.data.winRate} selected={props.state.opponent()} noted={props.noted}
        onPick={(name) => { props.state.pickOpponent(name); }} onOpenAll={() => { props.onOpenAll(); }}
      />
    </Show>
  );
}
