import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Updater } from "../shared/updater";
import { Section } from "./Section";
import { ToggleRow } from "./ToggleRow";

export function UpdaterCard(props: {
  readonly updater: Updater;
  readonly autoCheck: boolean;
  readonly onToggleAutoCheck: (checked: boolean) => void;
}): JSX.Element {
  return (
    <Section title={t("Mises à jour")}>
      {() => (
        <>
          <div class="flex flex-wrap items-center justify-between gap-2 text-sm">
            <span class="tabular-nums">Version actuelle : v{props.updater.currentVersion()}</span>
            <button
              type="button"
              class="btn btn-sm btn-neutral border-frame text-base-content"
              disabled={props.updater.busy() || !props.updater.allowed()}
              onClick={() => void props.updater.check()}
            >
              {props.updater.busy() ? "Recherche…" : "Rechercher une mise à jour"}
            </button>
          </div>
          <ToggleRow
            label={t("Rechercher automatiquement au démarrage (jamais en partie)")}
            checked={props.autoCheck}
            onChange={props.onToggleAutoCheck}
          />
          <Show when={props.updater.message()}>
            {(msg) => <p class="text-xs text-base-content/70">{msg()}</p>}
          </Show>
        </>
      )}
    </Section>
  );
}
