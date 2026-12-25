import { Match, Switch, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import type { LatestDebrief, Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { ClientStatus } from "./ClientStatus";
import { HubFailed, HubLoading } from "./HubStates";
import { LastGame } from "./LastGame";
import { PoolBuilds } from "./PoolBuilds";
import { PoolReady } from "./PoolReady";
import { SetupSteps } from "./SetupSteps";

export interface HubNavigation {
  readonly onOpenPool: () => void;
  readonly onOpenOverlay: () => void;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenDebrief: (matchId: number) => void;
}

export function HubView(props: {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly nav: HubNavigation;
}): JSX.Element {
  const pool = (): readonly string[] => poolChampions(props.store.config().championPool);
  const status = (): LatestDebrief["status"] => props.memory.latest().status;
  const ready = (): Extract<LatestDebrief, { readonly status: "ready" }> | null => {
    const latest = props.memory.latest();
    return latest.status === "ready" ? latest : null;
  };
  const builds = (): JSX.Element => (
    <PoolBuilds pool={pool()} review={props.memory.builds()} onOpenChampion={props.nav.onOpenChampion} onOpenPool={props.nav.onOpenPool} />
  );

  return (
    <div class="@container space-y-6">
      <ClientStatus store={props.store} />
      <Switch>
        <Match when={status() === "loading"}>
          <HubLoading reservePortrait={pool().length > 0} />
        </Match>
        <Match when={status() === "failed"}>
          <HubFailed onRetry={props.memory.reload} />
          {builds()}
        </Match>
        <Match when={ready()}>
          {(shown) => (
            <>
              <LastGame debrief={shown().debrief} onOpenDebrief={() => { props.nav.onOpenDebrief(shown().debrief.record.id); }} />
              {builds()}
            </>
          )}
        </Match>
        <Match when={pool().length > 0}><PoolReady store={props.store} nav={props.nav} /></Match>
        <Match when={true}><SetupSteps store={props.store} memory={props.memory} nav={props.nav} /></Match>
      </Switch>
    </div>
  );
}
