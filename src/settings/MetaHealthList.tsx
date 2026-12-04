import { createResource, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import {
  fetchMetaHealth,
  type ProviderHealth,
  type ProviderStatus,
  type ResolutionSource,
} from "../shared/ipc-meta-health";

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

const SOURCE_LABEL: Readonly<Record<ResolutionSource, string>> = {
  snapshot: "Snapshot",
  scraping: "Scraping",
  fallback: "Secours local",
};

const SOURCE_CLASS: Readonly<Record<ResolutionSource, string>> = {
  snapshot: "badge-success",
  scraping: "badge-warning",
  fallback: "badge-error",
};

function checkedAtLabel(epochSeconds: number): string {
  return new Date(epochSeconds * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

function formatAge(ageSecs: number): string {
  if (ageSecs < 60) {
    return "< 1 min";
  }
  const mins = Math.floor(ageSecs / 60);
  if (mins < 60) {
    return `${String(mins)} min`;
  }
  const hours = Math.floor(mins / 60);
  if (hours < 48) {
    return `${String(hours)} h`;
  }
  return `${String(Math.floor(hours / 24))} j`;
}

export function MetaHealthList(): JSX.Element {
  const [health, { refetch }] = createResource(fetchMetaHealth);
  const providers = (): readonly ProviderHealth[] => health()?.providers ?? [];
  const hasSummary = (): boolean => {
    const report = health();
    return report !== undefined && (report.activeSource !== null || report.snapshotAgeSecs !== null);
  };
  const hasData = (): boolean => hasSummary() || providers().length > 0;

  return (
    <div class="flex flex-col gap-2.5">
      <div class="flex items-center justify-between gap-2">
        <span class="text-[12.5px] text-base-content/70">{t("Sources méta")}</span>
        <button
          type="button"
          class="inline-flex h-7 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content"
          onClick={() => void refetch()}
        >
          <Icon name="reroll" size={14} />
          {t("Actualiser")}
        </button>
      </div>
      <Show when={hasData()} fallback={<p class="text-xs text-muted">{t("Aucune requête pour l'instant")}</p>}>
        <Show when={hasSummary() ? health() : undefined}>
          {(report) => (
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
              <Show when={report().activeSource}>
                {(source) => (
                  <span class="flex items-center gap-1.5 text-base-content/85">
                    <span class="text-muted">{t("Source active")}</span>
                    <span class={`badge badge-sm ${SOURCE_CLASS[source()]}`}>{t(SOURCE_LABEL[source()])}</span>
                  </span>
                )}
              </Show>
              <Show when={report().snapshotAgeSecs !== null}>
                <span class="text-muted tabular-nums">
                  {t("Âge du snapshot")} : {formatAge(report().snapshotAgeSecs ?? 0)}
                  <Show when={report().snapshotPatch}>
                    {(patch) => ` · ${patch()}`}
                  </Show>
                </span>
              </Show>
            </div>
          )}
        </Show>
        <Show when={providers().length > 0}>
          <ul class="flex flex-col gap-2 text-sm">
            <For each={providers()}>
              {(entry) => (
                <li class="flex flex-wrap items-center justify-between gap-2">
                  <span class="font-medium">{entry.provider}</span>
                  <span class={`badge badge-sm ${STATUS_CLASS[entry.status]}`}>{t(STATUS_LABEL[entry.status])}</span>
                  <span class="text-xs text-muted tabular-nums">{checkedAtLabel(entry.checkedAt)}</span>
                  <Show when={entry.detail.length > 0}>
                    <span class="w-full text-xs break-words text-muted">{entry.detail}</span>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </div>
  );
}
