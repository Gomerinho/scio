import type { JSX } from "solid-js";

import type { PoolSuggestion, StatGroup } from "../shared/memory-types";
import type { AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/updater";
import { AiHotkeysCard } from "./AiHotkeysCard";
import { ChampionPoolCard } from "./ChampionPoolCard";
import { MetaHealthCard } from "./MetaHealthCard";
import { OverlaySettingsCard } from "./OverlaySettingsCard";
import { UpdaterCard } from "./UpdaterCard";

interface SettingsViewProps {
  readonly config: AppConfig;
  readonly championNames: readonly string[];
  readonly secretStatus: SecretStatus;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly updater: Updater;
  readonly onSave: (next: AppConfig) => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
  readonly onSyncPatch: () => void;
  readonly stats: StatGroup;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
}

export function SettingsView(props: SettingsViewProps): JSX.Element {
  return (
    <div class="space-y-4">
      <div class="grid gap-4 md:grid-cols-2">
        <OverlaySettingsCard
          config={props.config}
          patchStatus={props.patchStatus}
          syncingPatch={props.syncingPatch}
          onSave={props.onSave}
          onSyncPatch={props.onSyncPatch}
        />
        <AiHotkeysCard
          ai={props.config.ai}
          hotkeys={props.config.hotkeys}
          secretStatus={props.secretStatus}
          onChangeAi={(ai) => {
            props.onSave({ ...props.config, ai });
          }}
          onChangeHotkeys={(hotkeys) => {
            props.onSave({ ...props.config, hotkeys });
          }}
          onSaveApiKey={props.onSaveApiKey}
          onClearApiKey={props.onClearApiKey}
        />
      </div>
      <ChampionPoolCard
        pool={props.config.championPool}
        championNames={props.championNames}
        stats={props.stats}
        onImportHistory={props.onImportHistory}
        onChange={(championPool) => {
          props.onSave({ ...props.config, championPool });
        }}
      />
      <MetaHealthCard />
      <UpdaterCard
        updater={props.updater}
        autoCheck={props.config.autoCheckUpdates}
        onToggleAutoCheck={(autoCheckUpdates) => {
          props.onSave({ ...props.config, autoCheckUpdates });
        }}
      />
    </div>
  );
}
