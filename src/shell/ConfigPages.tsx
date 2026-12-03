import { Show, type JSX } from "solid-js";

import { OverlayPreview } from "../in-game/InGameTab";
import { OverlayGuide } from "../overlay/OverlayGuide";
import { ChampionPoolCard } from "../settings/ChampionPoolCard";
import { OverlaySettingsCard } from "../settings/OverlaySettingsCard";
import { SettingsView } from "../settings/SettingsView";
import type { Memory } from "../shared/memory";
import type { ScioStore, Updater } from "../shared/store";
import { saveSettings } from "./saveSettings";

export function PoolPage(props: { readonly store: ScioStore; readonly memory: Memory }): JSX.Element {
  return (
    <ChampionPoolCard
      pool={props.store.config().championPool}
      championNames={props.store.championNames()}
      stats={props.memory.stats().rift}
      onImportHistory={props.memory.importHistory}
      onChange={(championPool) => {
        void saveSettings(props.store, { ...props.store.config(), championPool });
      }}
    />
  );
}

export function SettingsPage(props: { readonly store: ScioStore; readonly updater: Updater }): JSX.Element {
  return (
    <SettingsView
      config={props.store.config()}
      secretStatus={props.store.secretStatus()}
      updater={props.updater}
      patchStatus={props.store.patchStatus()}
      syncingPatch={props.store.syncingPatch()}
      onSave={(next) => void saveSettings(props.store, next)}
      onSyncPatch={() => void props.store.syncPatch()}
      onSaveApiKey={(provider, key) => void props.store.saveApiKey(provider, key)}
      onClearApiKey={(provider) => void props.store.clearApiKey(provider)}
    />
  );
}

export function OverlayPage(props: { readonly store: ScioStore }): JSX.Element {
  return (
    <div class="space-y-3.5">
      <Show when={props.store.overlayMode() === "edit" || props.store.snapshot().inGame === null}>
        <OverlayPreview store={props.store} />
      </Show>
      <OverlayGuide />
      <OverlaySettingsCard
        config={props.store.config()}
        onSave={(next) => void saveSettings(props.store, next)}
      />
    </div>
  );
}
