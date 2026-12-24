import { createResource, createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { fetchMetaHealth, type ProviderHealth, type ProviderStatus, type ResolutionSource } from "../shared/ipc";
import type { AppConfig, DataSourceMode, DataSyncStatus, EloBracket } from "../shared/types";
import { FieldRow, Section, StackedField } from "./ToggleRow";

type Tone = "text-success" | "text-warning" | "text-error";
const STATUS_BADGE: Readonly<Record<ProviderStatus, readonly [string, Tone]>> = {
  ok: ["Opérationnel", "text-success"],
  network: ["Injoignable", "text-warning"],
  broken: ["Format modifié", "text-error"],
};
const SOURCE_BADGE: Readonly<Record<ResolutionSource, readonly [string, Tone]>> = {
  snapshot: ["Snapshot", "text-success"],
  scraping: ["Scraping", "text-warning"],
  fallback: ["Secours local", "text-error"],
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
    <div>
      <div class="flex items-center justify-between gap-4">
        {t("Sources méta")}
        <button type="button" class="btn h-9" onClick={() => void refetch()}>{t("Actualiser")}</button>
      </div>
      <Show when={hasSummary() || providers().length > 0} fallback={<p class="text-xs text-muted">{t("Aucune requête pour l'instant")}</p>}>
        <p class="text-xs text-muted">
          <Show when={health()?.activeSource}>{(source) => <>{t("Source active")} : <span class={SOURCE_BADGE[source()][1]}>{t(SOURCE_BADGE[source()][0])}</span>. </>}</Show>
          <Show when={health()?.snapshotAgeSecs ?? null}>{(age) => <>{t("Âge du snapshot")} : {formatAge(age())}<Show when={health()?.snapshotPatch}>{(patch) => <>, {t("patch")} {patch()}</>}</Show>.</>}</Show>
        </p>
        <ul class="mt-3 space-y-2">
          <For each={providers()}>
            {(entry) => (
              <li class="grid grid-cols-[minmax(0,1fr)_auto_48px] gap-x-4">
                <span>{entry.provider}</span>
                <span class={STATUS_BADGE[entry.status][1]}>{t(STATUS_BADGE[entry.status][0])}</span>
                <span class="text-right text-muted">{new Date(entry.checkedAt * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}</span>
                <Show when={entry.detail.length > 0}><span class="col-span-full text-xs break-words text-muted">{entry.detail}</span></Show>
              </li>
            )}
          </For>
        </ul>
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
                class="scio-field w-52"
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
            label={() => <>{props.patchStatus === null ? t("Catalogue local intégré") : `${t("Patch")} ${props.patchStatus.patch}`}</>}
            sub={() => (
              <Show when={props.patchStatus}>
                {(status) => <>{status().itemCount} {t("objets")}, {status().augmentCount} {t("augments")}</>}
              </Show>
            )}
          >
            {() => (
              <button type="button" class="btn h-9" disabled={props.syncingPatch} onClick={() => { props.onSyncPatch(); }}>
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
    `${props.config.dataSource === "mock" ? t("Serveur mock") : t("Client LoL")}, ${props.config.lcuLockfilePath === "" ? t("lockfile auto") : t("lockfile personnalisé")}`;
  return (
    <Section title={t("Avancé et diagnostic")}>
      {() => (
        <>
          <button type="button" class="flex min-h-9 w-full items-center gap-3 text-left" aria-expanded={open()} onClick={() => { setOpen((prev) => !prev); }}>
            <span class="min-w-0 truncate">{summary()}</span>
            <Icon name="chevronDown" size={16} class={`ml-auto text-muted transition-transform ${open() ? "rotate-180" : ""}`} />
          </button>
          <Show when={open()}>
            <StackedField label={t("Source des données")}>
              {() => (
                <select
                  class="scio-field w-full" value={props.config.dataSource}
                  onChange={(event) => {
                    const dataSource = parseDataSourceMode(event.currentTarget.value);
                    if (dataSource !== null) { props.onSave({ ...props.config, dataSource }); }
                  }}
                >
                  <option value="live">{t("Client LoL (LCU + Live API)")}</option>
                  <Show when={import.meta.env.DEV || props.config.dataSource === "mock"}><option value="mock">{t("Serveur mock / replay (dev)")}</option></Show>
                </select>
              )}
            </StackedField>
            <StackedField label={t("Chemin du lockfile LCU")}>
              {() => (
                <input
                  type="text" class="scio-field w-full" placeholder={t("Détecté automatiquement")} value={props.config.lcuLockfilePath}
                  onChange={(event) => { props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() }); }}
                />
              )}
            </StackedField>
            <MetaHealthList />
          </Show>
        </>
      )}
    </Section>
  );
}
