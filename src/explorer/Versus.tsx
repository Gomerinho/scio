import { Match, Switch, type JSX } from "solid-js";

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
    <Switch>
      <Match when={props.state.mode() === "rift"}>
        <MatchupCard
          matchups={props.data.matchups} selected={props.state.opponent()} noted={props.noted}
          onPick={(name) => { props.state.pickOpponent(name); }} onOpenAll={() => { props.onOpenAll(); }}
        />
      </Match>
      <Match when={props.state.mode() === "mayhem"}>
        <AugmentCard augments={props.data.augments} />
      </Match>
    </Switch>
  );
}
