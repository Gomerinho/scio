import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Updater } from "../shared/updater";

export function UpdaterCard(props: {
  readonly updater: Updater;
  readonly autoCheck: boolean;
  readonly onToggleAutoCheck: (checked: boolean) => void;
}): JSX.Element {
  return (
    <div class="scio-panel">
      <div class="flex flex-col gap-3 p-4">
        <h2 class="scio-label">{t("Mises à jour")}</h2>
        <div class="flex flex-wrap items-center justify-between gap-2 text-sm">
          <span class="tabular-nums">Version actuelle : v{props.updater.currentVersion()}</span>
          <button
            type="button"
            class="btn btn-xs btn-outline"
            disabled={props.updater.busy() || !props.updater.allowed()}
            onClick={() => void props.updater.check()}
          >
            {props.updater.busy() ? "Recherche…" : "Rechercher une mise à jour"}
          </button>
        </div>
        <label class="label cursor-pointer justify-start gap-3 p-0">
          <input
            type="checkbox"
            class="checkbox checkbox-xs checkbox-primary"
            checked={props.autoCheck}
            onChange={(e) => { props.onToggleAutoCheck(e.currentTarget.checked); }}
          />
          <span class="text-[13px] text-base-content/85">Rechercher automatiquement au démarrage (jamais en partie)</span>
        </label>
        <Show when={props.updater.message()}>
          {(msg) => <p class="text-xs text-base-content/70">{msg()}</p>}
        </Show>
      </div>
    </div>
  );
}
