import { createResource, createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { fetchMetaHealth, type ProviderHealth, type ProviderStatus, type ResolutionSource } from "../shared/ipc";
import type { AppConfig, DataSourceMode, DataSyncStatus, EloBracket } from "../shared/types";
import { FieldRow, Section } from "./ToggleRow";

const STATUS_BADGE: Readonly<Record<ProviderStatus, readonly [string, string]>> = {
  ok: ["Opérationnel", "badge-success"],
  network: ["Injoignable", "badge-warning"],
  broken: ["Format modifié", "badge-error"],
};
const SOURCE_BADGE: Readonly<Record<ResolutionSource, readonly [string, string]>> = {
  snapshot: ["Snapshot", "badge-success"],
  scraping: ["Scraping", "badge-warning"],
  fallback: ["Secours local", "badge-error"],
};

const parseDataSourceMode = (value: string): DataSourceMode | null => (value === "live" || value === "mock" ? value : null);
const parseEloBracket = (value: string): EloBracket | null =>
  value === "emeraldPlus" || value === "gold" || value === "allRanks" ? value : null;

function formatAge(ageSecs: number): string {
  if (ageSecs < 60) { return "< 1 min"; }
  const mins = Math.floor(ageSecs / 60);
  if (mins < 60) { return `${String(mins)} min`; }
  const hours = Math.floor(mins / 60);
  return hours < 48 ? `${String(hours)} h` : `${String(Math.floor(hours / 24))} j`;
}

function MetaHealthList(): JSX.Element {
  const [health, { refetch }] = createResource(fetchMetaHealth);
  const providers = (): readonly ProviderHealth[] => health()?.providers ?? [];
  const hasSummary = (): boolean => {
    const report = health();
    return report !== undefined && (report.activeSource !== null || report.snapshotAgeSecs !== null);
  };
  return (
    <div class="flex flex-col gap-2.5">
      <div class="flex items-center justify-between gap-2">
        <span class="text-[12.5px] text-base-content/70">{t("Sources méta")}</span>
        <button type="button" class="inline-flex h-7 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content" onClick={() => void refetch()}>
          <Icon name="reroll" size={14} />
          {t("Actualiser")}
        </button>
      </div>
      <Show when={hasSummary() || providers().length > 0} fallback={<p class="text-xs text-muted">{t("Aucune requête pour l'instant")}</p>}>
        <Show when={hasSummary() ? health() : undefined}>
          {(report) => (
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
              <Show when={report().activeSource}>
                {(source) => (
                  <span class="flex items-center gap-1.5 text-base-content/85">
                    <span class="text-muted">{t("Source active")}</span>
                    <span class={`badge badge-sm ${SOURCE_BADGE[source()][1]}`}>{t(SOURCE_BADGE[source()][0])}</span>
                  </span>
                )}
              </Show>
              <Show when={report().snapshotAgeSecs !== null}>
                <span class="text-muted tabular-nums">
                  {t("Âge du snapshot")} : {formatAge(report().snapshotAgeSecs ?? 0)}
                  <Show when={report().snapshotPatch}>{(patch) => ` · ${patch()}`}</Show>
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
                  <span class={`badge badge-sm ${STATUS_BADGE[entry.status][1]}`}>{t(STATUS_BADGE[entry.status][0])}</span>
                  <span class="text-xs text-muted tabular-nums">
                    {new Date(entry.checkedAt * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}
                  </span>
                  <Show when={entry.detail.length > 0}><span class="w-full text-xs break-words text-muted">{entry.detail}</span></Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </div>
  );
}

export function MetaCard(props: {
  readonly config: AppConfig;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
}): JSX.Element {
  return (
    <Section title={t("Méta")}>
      {() => (
        <>
          <FieldRow label={() => t("Tranche Elo")} sub={() => t("Référence des builds, counters et taux de victoire en Champ Select.")}>
            {() => (
              <select
                class="select select-bordered select-sm w-44"
                aria-label={t("Tranche Elo")}
                value={props.config.eloBracket}
                onChange={(event) => {
                  const eloBracket = parseEloBracket(event.currentTarget.value);
                  if (eloBracket !== null) { props.onSave({ ...props.config, eloBracket }); }
                }}
              >
                <option value="emeraldPlus">Émeraude+</option>
                <option value="gold">Or</option>
                <option value="allRanks">{t("Tous les rangs")}</option>
              </select>
            )}
          </FieldRow>
          <FieldRow
            label={() => <span class="tabular-nums">{props.patchStatus === null ? t("Catalogue local intégré") : `${t("Patch")} ${props.patchStatus.patch}`}</span>}
            sub={() => (
              <Show when={props.patchStatus}>
                {(status) => <span class="tabular-nums">{status().itemCount} {t("objets")} · {status().augmentCount} {t("augments")}</span>}
              </Show>
            )}
          >
            {() => (
              <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" disabled={props.syncingPatch} onClick={() => { props.onSyncPatch(); }}>
                {props.syncingPatch ? t("Synchronisation…") : t("Synchroniser")}
              </button>
            )}
          </FieldRow>
        </>
      )}
    </Section>
  );
}

export function AdvancedCard(props: { readonly config: AppConfig; readonly onSave: (next: AppConfig) => void }): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const summary = (): string =>
    `${props.config.dataSource === "mock" ? t("Serveur mock") : t("Client LoL")} · ${props.config.lcuLockfilePath === "" ? t("lockfile auto") : t("lockfile personnalisé")}`;
  return (
    <section class="scio-panel flex flex-col gap-3.5 px-4" classList={{ "py-4": open(), "py-3": !open() }}>
      <button type="button" class="flex min-h-7 w-full items-center gap-2.5 text-left" aria-expanded={open()} onClick={() => { setOpen((prev) => !prev); }}>
        <h2 class="scio-label shrink-0">{t("Avancé et diagnostic")}</h2>
        <Show when={!open()}><span class="min-w-0 truncate text-xs text-muted">{summary()}</span></Show>
        <Icon name="chevronDown" size={16} class={`ml-auto text-muted transition-transform ${open() ? "rotate-180" : ""}`} />
      </button>
      <Show when={open()}>
        <label class="flex flex-col gap-1.5">
          <span class="text-[12.5px] text-base-content/70">{t("Source des données")}</span>
          <select
            class="select select-bordered select-sm w-full"
            value={props.config.dataSource}
            onChange={(event) => {
              const dataSource = parseDataSourceMode(event.currentTarget.value);
              if (dataSource !== null) { props.onSave({ ...props.config, dataSource }); }
            }}
          >
            <option value="live">{t("Client LoL (LCU + Live API)")}</option>
            <Show when={import.meta.env.DEV || props.config.dataSource === "mock"}>
              <option value="mock">{t("Serveur mock / replay (dev)")}</option>
            </Show>
          </select>
        </label>
        <label class="flex flex-col gap-1.5">
          <span class="text-[12.5px] text-base-content/70">{t("Chemin du lockfile LCU")}</span>
          <input
            type="text"
            class="input input-bordered input-sm w-full"
            placeholder={t("Détecté automatiquement")}
            value={props.config.lcuLockfilePath}
            onChange={(event) => { props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() }); }}
          />
        </label>
        <MetaHealthList />
      </Show>
    </section>
  );
}
