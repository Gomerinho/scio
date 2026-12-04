import type { JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Updater } from "../shared/updater";
import { Section } from "./Section";
import { FieldRow, ToggleRow } from "./ToggleRow";

export function UpdaterCard(props: {
  readonly updater: Updater;
  readonly autoCheck: boolean;
  readonly onToggleAutoCheck: (checked: boolean) => void;
}): JSX.Element {
  return (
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
            checked={props.autoCheck}
            onChange={props.onToggleAutoCheck}
          />
        </>
      )}
    </Section>
  );
}
