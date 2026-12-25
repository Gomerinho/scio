import { Show, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import type { ChampionPoolConfig } from "../shared/types";
import { formatEloLabel } from "../shared/format";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { LastGame } from "./LastGame";
import { PoolBuilds } from "./PoolBuilds";
import { SetupSteps } from "./SetupSteps";

export interface HubNavigation {
  readonly onOpenPool: () => void;
  readonly onOpenSettings: () => void;
  readonly onOpenOverlay: () => void;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenDebrief: (matchId: number) => void;
}

export function HubView(props: {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly nav: HubNavigation;
}): JSX.Element {
  const pool = (): ChampionPoolConfig => props.store.config().championPool;

  return (
    <div class="@container space-y-12 pt-4">
      <Show
        when={props.memory.debrief()}
        fallback={
          <SetupSteps
            pool={poolChampions(pool())}
            eloLabel={formatEloLabel(props.store.config().eloBracket)}
            overlay={props.store.config().overlay}
            onOpenPool={props.nav.onOpenPool}
            onOpenSettings={props.nav.onOpenSettings}
            onOpenOverlay={props.nav.onOpenOverlay}
          />
        }
      >
        {(debrief) => (
          <LastGame debrief={debrief()} onOpenDebrief={() => { props.nav.onOpenDebrief(debrief().record.id); }} />
        )}
      </Show>
      <PoolBuilds
        pool={poolChampions(pool())}
        review={props.memory.builds()}
        onOpenChampion={props.nav.onOpenChampion}
      />
    </div>
  );
}
