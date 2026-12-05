import { Show, type JSX } from "solid-js";

import { POOL_ROLES } from "../explorer/champions-model";
import type { ChampionPoolConfig } from "../shared/config-types";
import { formatEloLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { LastGameCard } from "./LastGameCard";
import { PoolBuilds } from "./PoolBuilds";
import { SetupSteps } from "./SetupSteps";

export interface HubNavigation {
  readonly onOpenPool: () => void;
  readonly onOpenSettings: () => void;
  readonly onOpenOverlay: () => void;
  readonly onOpenChampions: () => void;
  readonly onOpenChampion: (champion: string) => void;
  readonly onOpenDebrief: (matchId: number) => void;
  readonly onOpenProgress: () => void;
}

export function HubView(props: {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly loading: boolean;
  readonly nav: HubNavigation;
}): JSX.Element {
  const pool = (): ChampionPoolConfig => props.store.config().championPool;
  const poolSize = (): number => new Set(POOL_ROLES.flatMap((role) => pool()[role])).size;

  return (
    <div class="space-y-3">
      <Show when={props.loading}>
        <p class="text-[12.5px] text-base-content/70">
          {t("Chargement de la partie")} · {t("L'overlay s'affichera tout seul dès ton arrivée sur la carte.")}
        </p>
      </Show>
      <div class="grid grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)] items-start gap-6">
        <Show
          when={props.memory.debrief()}
          fallback={
            <SetupSteps
              poolSize={poolSize()}
              eloLabel={formatEloLabel(props.store.config().eloBracket)}
              overlay={props.store.config().overlay}
              onOpenPool={props.nav.onOpenPool}
              onOpenSettings={props.nav.onOpenSettings}
              onOpenOverlay={props.nav.onOpenOverlay}
            />
          }
        >
          {(debrief) => (
            <LastGameCard
              debrief={debrief()}
              review={props.memory.builds()}
              elo={props.store.config().eloBracket}
              onOpenDebrief={() => { props.nav.onOpenDebrief(debrief().record.id); }}
            />
          )}
        </Show>
        <PoolBuilds
          pool={pool()}
          review={props.memory.builds()}
          plan={props.memory.stats().rift.plan}
          onOpenChampion={props.nav.onOpenChampion}
          onOpenChampions={props.nav.onOpenChampions}
          onOpenProgress={props.nav.onOpenProgress}
        />
      </div>
    </div>
  );
}
