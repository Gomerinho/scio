import type { JSX } from "solid-js";

import type { AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import { AiHotkeysCard } from "./AiHotkeysCard";
import { ChampionPoolCard } from "./ChampionPoolCard";
import { OverlaySettingsCard } from "./OverlaySettingsCard";

interface SettingsViewProps {
  readonly config: AppConfig;
  readonly championNames: readonly string[];
  readonly secretStatus: SecretStatus;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
  readonly onSyncPatch: () => void;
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
        onChange={(championPool) => {
          props.onSave({ ...props.config, championPool });
        }}
      />
    </div>
  );
}
