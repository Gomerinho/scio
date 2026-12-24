import { Show, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import type { ChampionPoolConfig } from "../shared/types";
import { formatEloLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { LastGame } from "./LastGame";
import { PoolBuilds } from "./PoolBuilds";
import { SetupSteps } from "./SetupSteps";

export interface HubNavigation {
  readonly onOpenPool: () => void;
  readonly onOpenSettings: () => void;
  readonly onOpenOverlay: () => void;
  readonly onOpenChampions: () => void;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenDebrief: (matchId: number) => void;
}

export function HubView(props: {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly loading: boolean;
  readonly nav: HubNavigation;
}): JSX.Element {
  const pool = (): ChampionPoolConfig => props.store.config().championPool;

  return (
    <div class="@container space-y-12 pt-4">
      <Show when={props.loading}>
        <p class="text-lg">{t("Chargement de la partie.")} <span class="text-muted">{t("L'overlay s'affichera tout seul dès ton arrivée sur la carte.")}</span></p>
      </Show>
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
          <LastGame debrief={debrief()} elo={props.store.config().eloBracket} onOpenDebrief={() => { props.nav.onOpenDebrief(debrief().record.id); }} />
        )}
      </Show>
      <PoolBuilds
        pool={poolChampions(pool())}
        review={props.memory.builds()}
        onOpenChampion={props.nav.onOpenChampion}
        onOpenChampions={props.nav.onOpenChampions}
      />
    </div>
  );
}
