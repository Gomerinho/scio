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

export function MetaHealthList(): JSX.Element {
  const [health, { refetch }] = createResource(fetchMetaHealth);
  return (
    <div class="flex flex-col gap-2.5 border-t border-line pt-3.5">
      <div class="flex items-center justify-between gap-2">
        <h3 class="scio-label">{t("Sources méta")}</h3>
        <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" onClick={() => void refetch()}>
          {t("Actualiser")}
        </button>
      </div>
      <Show
        when={(health() ?? []).length > 0}
        fallback={<p class="text-xs text-muted">{t("Aucune requête pour l'instant")}</p>}
      >
        <ul class="flex flex-col gap-2 text-sm">
          <For each={health()}>
            {(entry) => (
              <li class="flex flex-wrap items-center justify-between gap-2">
                <span class="font-medium">{entry.provider}</span>
                <span class={`badge badge-sm ${STATUS_CLASS[entry.status]}`}>{STATUS_LABEL[entry.status]}</span>
                <span class="text-xs text-muted tabular-nums">{checkedAtLabel(entry.checkedAt)}</span>
                <Show when={entry.detail.length > 0}>
                  <span class="w-full text-xs break-words text-muted">{entry.detail}</span>
                </Show>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
