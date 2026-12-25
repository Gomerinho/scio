import { Show, type JSX } from "solid-js";

import { poolChampions } from "../explorer/champions-model";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import { Portrait, PortraitName } from "../shell/Portrait";
import type { HubNavigation } from "./HubView";
import { MAX_POOL_TILES, PoolGrid } from "./PoolGrid";
import { PresetRows } from "./SetupSteps";

export function PoolReady(props: { readonly store: ScioStore; readonly nav: HubNavigation }): JSX.Element {
  const champions = (): readonly string[] => poolChampions(props.store.config().championPool);
  const first = (): string => champions()[0] ?? "";
  const hidden = (): number => champions().length - MAX_POOL_TILES;
  return (
    <>
      <Portrait champion={first()}>
        {() => <><PortraitName name={first()} /><p class="mt-2 text-lg">{t("Premier de ton pool")}</p></>}
      </Portrait>
      <section>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <h1 class="text-title">{t("Ton pool est prêt")}</h1>
          <span class="flex items-center gap-3 text-muted">
            <Show when={hidden() > 0}>{t("et")} {hidden()} {hidden() > 1 ? t("autres") : t("autre")}</Show>
            <button type="button" class="btn h-9 bg-base-300 text-base-content hover:brightness-125" onClick={() => { props.nav.onOpenPool(); }}>{t("Modifier le pool")}</button>
          </span>
        </div>
        <PoolGrid pool={props.store.config().championPool} onOpenChampion={props.nav.onOpenChampion} />
      </section>
      <ul class="scio-panel divide-y divide-line">
        <PresetRows numbered={false} store={props.store} onOpenOverlay={props.nav.onOpenOverlay} />
      </ul>
    </>
  );
}
