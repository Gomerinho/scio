import type { JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AppConfig } from "../shared/types";
import { Section } from "./Section";
import { ToggleRow } from "./ToggleRow";

export function GeneralCard(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  return (
    <Section title={t("Général")}>
      {() => (
        <>
          <label class="flex items-center justify-between gap-3">
            <span class="text-[13px] text-base-content/85">{t("Langue")}</span>
            <select
              class="select select-bordered select-sm w-44"
              value={props.config.language}
              onChange={(event) => {
                props.onSave({ ...props.config, language: event.currentTarget.value === "en" ? "en" : "fr" });
              }}
            >
              <option value="fr">Français</option>
              <option value="en">English</option>
            </select>
          </label>
          <ToggleRow
            label={t("Lancer Scio au démarrage de Windows")}
            checked={props.config.autostart}
            onChange={(autostart) => { props.onSave({ ...props.config, autostart }); }}
          />
          <ToggleRow
            label={t("Masquer la fenêtre principale au lancement d'une partie")}
            checked={props.config.autoHideMainOnGameStart}
            onChange={(autoHideMainOnGameStart) => { props.onSave({ ...props.config, autoHideMainOnGameStart }); }}
          />
        </>
      )}
    </Section>
  );
}
