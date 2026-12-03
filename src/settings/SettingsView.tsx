import type { JSX } from "solid-js";

import type { AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/updater";
import { AiCard } from "./AiCard";
import { DataCard } from "./DataCard";
import { GeneralCard } from "./GeneralCard";
import { HotkeysSection } from "./HotkeysSection";
import { UpdaterCard } from "./UpdaterCard";

interface SettingsViewProps {
  readonly config: AppConfig;
  readonly secretStatus: SecretStatus;
  readonly updater: Updater;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}

export function SettingsView(props: SettingsViewProps): JSX.Element {
  return (
    <div class="grid items-start gap-3.5 lg:grid-cols-2">
      <div class="space-y-3.5">
        <GeneralCard config={props.config} onSave={props.onSave} />
        <AiCard
          ai={props.config.ai}
          secretStatus={props.secretStatus}
          onChangeAi={(ai) => { props.onSave({ ...props.config, ai }); }}
          onSaveApiKey={props.onSaveApiKey}
          onClearApiKey={props.onClearApiKey}
        />
        <HotkeysSection hotkeys={props.config.hotkeys} onChange={(hotkeys) => { props.onSave({ ...props.config, hotkeys }); }} />
      </div>
      <div class="space-y-3.5">
        <DataCard
          config={props.config}
          patchStatus={props.patchStatus}
          syncingPatch={props.syncingPatch}
          onSave={props.onSave}
          onSyncPatch={props.onSyncPatch}
        />
        <UpdaterCard
          updater={props.updater}
          autoCheck={props.config.autoCheckUpdates}
          onToggleAutoCheck={(autoCheckUpdates) => { props.onSave({ ...props.config, autoCheckUpdates }); }}
        />
      </div>
    </div>
  );
}
