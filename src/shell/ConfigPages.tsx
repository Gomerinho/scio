import type { JSX } from "solid-js";

import { OverlayStudio } from "../overlay/OverlayStudio";
import { SettingsView } from "../settings/SettingsView";
import type { ScioStore, Updater } from "../shared/store";
import { saveSettings } from "./saveSettings";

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
  return <OverlayStudio store={props.store} />;
}
