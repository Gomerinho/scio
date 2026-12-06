import type { JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/updater";
import { AiCard } from "./AiCard";
import { AdvancedCard, MetaCard } from "./DataCard";
import { FieldRow, Section, ToggleRow } from "./ToggleRow";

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
        <Section title={t("Général")}>
          {() => (
            <>
              <FieldRow label={() => t("Langue")}>
                {() => (
                  <select
                    class="select select-bordered select-sm w-44"
                    aria-label={t("Langue")}
                    value={props.config.language}
                    onChange={(event) => { props.onSave({ ...props.config, language: event.currentTarget.value === "en" ? "en" : "fr" }); }}
                  >
                    <option value="fr">Français</option>
                    <option value="en">English</option>
                  </select>
                )}
              </FieldRow>
              <ToggleRow label={t("Lancer Scio au démarrage de Windows")} checked={props.config.autostart} onChange={(autostart) => { props.onSave({ ...props.config, autostart }); }} />
              <ToggleRow label={t("Masquer la fenêtre au lancement d'une partie")} sub={t("L'overlay reste affiché.")} checked={props.config.autoHideMainOnGameStart} onChange={(autoHideMainOnGameStart) => { props.onSave({ ...props.config, autoHideMainOnGameStart }); }} />
            </>
          )}
        </Section>
        <MetaCard config={props.config} patchStatus={props.patchStatus} syncingPatch={props.syncingPatch} onSave={props.onSave} onSyncPatch={props.onSyncPatch} />
        <Section title={t("Mises à jour")}>
          {() => (
            <>
              <FieldRow label={() => <span class="tabular-nums">{t("Version")} {props.updater.currentVersion()}</span>} sub={() => props.updater.message()}>
                {() => (
                  <button
                    type="button"
                    class="btn btn-sm btn-neutral border-frame text-base-content"
                    disabled={props.updater.busy() || !props.updater.allowed()}
                    onClick={() => void props.updater.check()}
                  >
                    {props.updater.busy() ? t("Recherche…") : t("Rechercher")}
                  </button>
                )}
              </FieldRow>
              <ToggleRow
                label={t("Rechercher au démarrage")}
                sub={t("Jamais pendant une partie.")}
                checked={props.config.autoCheckUpdates}
                onChange={(autoCheckUpdates) => { props.onSave({ ...props.config, autoCheckUpdates }); }}
              />
            </>
          )}
        </Section>
      </div>
      <div class="space-y-3.5">
        <AiCard
          ai={props.config.ai}
          secretStatus={props.secretStatus}
          onChangeAi={(ai) => { props.onSave({ ...props.config, ai }); }}
          onSaveApiKey={props.onSaveApiKey}
          onClearApiKey={props.onClearApiKey}
        />
        <AdvancedCard config={props.config} onSave={props.onSave} />
      </div>
    </div>
  );
}
