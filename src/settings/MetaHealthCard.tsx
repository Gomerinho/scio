import { createResource, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { fetchMetaHealth, type ProviderStatus } from "../shared/ipc-meta-health";

const STATUS_LABEL: Readonly<Record<ProviderStatus, string>> = {
  ok: "Opérationnel",
  network: "Injoignable",
  broken: "Format modifié",
};

const STATUS_CLASS: Readonly<Record<ProviderStatus, string>> = {
  ok: "badge-success",
  network: "badge-warning",
  broken: "badge-error",
};

function checkedAtLabel(epochSeconds: number): string {
  return new Date(epochSeconds * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

export function MetaHealthCard(): JSX.Element {
  const [health, { refetch }] = createResource(fetchMetaHealth);
  return (
    <div class="scio-panel">
      <div class="flex flex-col gap-3 p-4">
        <div class="flex items-center justify-between gap-2">
          <h2 class="scio-label">{t("Sources méta")}</h2>
          <button type="button" class="btn btn-xs btn-outline" onClick={() => void refetch()}>
            {t("Actualiser")}
          </button>
        </div>
        <Show
          when={(health() ?? []).length > 0}
          fallback={<p class="text-xs text-base-content/70">Aucune requête pour l'instant</p>}
        >
          <ul class="flex flex-col gap-2 text-sm">
            <For each={health()}>
              {(entry) => (
                <li class="flex flex-wrap items-center justify-between gap-2">
                  <span class="font-medium">{entry.provider}</span>
                  <span class={`badge badge-sm ${STATUS_CLASS[entry.status]}`}>{STATUS_LABEL[entry.status]}</span>
                  <span class="tabular-nums text-xs text-base-content/70">{checkedAtLabel(entry.checkedAt)}</span>
                  <Show when={entry.detail.length > 0}>
                    <span class="w-full break-words text-xs text-base-content/60">{entry.detail}</span>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </div>
  );
}
