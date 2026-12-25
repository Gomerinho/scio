import { Match, Switch, type JSX } from "solid-js";

import { Skeleton } from "../shared/Skeleton";
import { ChampionPortrait } from "./ChampionHero";
import { ChampionSheet } from "./ChampionSheet";
import { ExploreError } from "./ChampionStates";
import type { ChampionsPageProps, Explore } from "./explore-state";
import { Versus } from "./Versus";

export function OpenedChampion(props: {
  readonly champion: string;
  readonly explore: Explore;
  readonly page: ChampionsPageProps;
  readonly onOpenMatchups: () => void;
}): JSX.Element {
  const state = (): ChampionsPageProps["shell"]["state"] => props.page.shell.state;
  return (
    <>
      <ChampionPortrait champion={props.champion} result={props.explore.shown()} state={state()} memory={props.page.memory} />
      <Switch fallback={<Skeleton />}>
        <Match when={props.explore.failure()}>
          {(message) => (
            <ExploreError
              champion={props.champion} message={message()} opponent={state().opponent()}
              onRetry={() => { props.explore.retry(); }} onBack={() => { state().showList(); }} onClearOpponent={() => { state().pickOpponent(null); }}
            />
          )}
        </Match>
        <Match when={props.explore.shown()}>
          {(data) => (
            <ChampionSheet
              result={data()} page={props.page}
              versus={(noted) => <Versus data={data()} state={state()} noted={noted} onOpenAll={() => { props.onOpenMatchups(); }} />}
            />
          )}
        </Match>
      </Switch>
    </>
  );
}
