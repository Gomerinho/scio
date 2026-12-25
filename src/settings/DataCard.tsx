import { createResource, createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { fetchMetaHealth, type ProviderHealth, type ProviderStatus, type ResolutionSource } from "../shared/ipc";
import type { AppConfig, DataSourceMode, DataSyncStatus, EloBracket } from "../shared/types";
import { BUTTON, FIELD, FieldRow, Section } from "./ToggleRow";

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
  const [loaded, { refetch }] = createResource(fetchMetaHealth);
  const health = (): ReturnType<typeof loaded> => (loaded.state === "ready" || loaded.state === "refreshing" ? loaded.latest : undefined);
  const providers = (): readonly ProviderHealth[] => health()?.providers ?? [];
  const hasSummary = (): boolean => {
    const report = health();
    return report !== undefined && (report.activeSource !== null || report.snapshotAgeSecs !== null);
  };
  return (
    <>
      <FieldRow
        label={t("Sources méta")}
        sub={() => (
          <Show when={hasSummary() || providers().length > 0} fallback={t("Aucune requête pour l'instant")}>
            <Show when={health()?.activeSource}>{(source) => <>{t("Source active")} : <span class={SOURCE_BADGE[source()][1]}>{t(SOURCE_BADGE[source()][0])}</span>. </>}</Show>
            <Show when={health()?.snapshotAgeSecs ?? null}>{(age) => <>{t("Âge du snapshot")} : {formatAge(age())}<Show when={health()?.snapshotPatch}>{(patch) => <>, {t("patch")} {patch()}</>}</Show>.</>}</Show>
          </Show>
        )}
      >
        {() => <button type="button" class={BUTTON} onClick={() => void refetch()}>{t("Actualiser")}</button>}
      </FieldRow>
      <For each={providers()}>
        {(entry) => (
          <div class="grid grid-cols-[minmax(0,1fr)_auto_48px] content-center gap-x-4">
            <span>{entry.provider}</span>
            <span class={STATUS_BADGE[entry.status][1]}>{t(STATUS_BADGE[entry.status][0])}</span>
            <span class="text-right text-muted tabular-nums">{new Date(entry.checkedAt * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}</span>
            <Show when={entry.detail.length > 0}><span class="col-span-full text-xs break-words text-muted">{entry.detail}</span></Show>
          </div>
        )}
      </For>
    </>
  );
}

export function MetaCard(props: {
  readonly config: AppConfig;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
}): JSX.Element {
  const catalogStatus = (): string => {
    const patch = props.patchStatus?.patch.split(".").slice(0, 2).join(".");
    return patch === undefined ? t("Version intégrée à Scio, pas encore synchronisée.") : `${t("Patch")} ${patch}, ${t("mis à jour automatiquement.")}`;
  };
  return (
    <Section title={t("Données")}>
      {() => (
        <>
          <FieldRow label={t("Tranche Elo")} sub={() => t("Parties prises en compte pour les builds et les taux de victoire.")}>
            {() => (
              <select
                class={`${FIELD} w-52`}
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
          <FieldRow label={t("Catalogue du jeu")} sub={catalogStatus}>
            {() => (
              <button type="button" class={BUTTON} disabled={props.syncingPatch} onClick={() => { props.onSyncPatch(); }}>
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
  return (
    <Section title={t("Avancé")}>
      {() => (
        <>
          <button type="button" class="flex w-full items-center gap-3 text-left" aria-expanded={open()} onClick={() => { setOpen((prev) => !prev); }}>
            {t("Connexion au client et état des sources")}
            <Icon name="chevronDown" size={16} class={`ml-auto text-muted transition-transform ${open() ? "rotate-180" : ""}`} />
          </button>
          <Show when={open()}>
            <Show when={import.meta.env.DEV || props.config.dataSource === "mock"}>
              <FieldRow label={t("Source des données")}>
                {() => (
                  <select
                    class={`${FIELD} w-52`}
                    aria-label={t("Source des données")}
                    value={props.config.dataSource}
                    onChange={(event) => {
                      const dataSource = parseDataSourceMode(event.currentTarget.value);
                      if (dataSource !== null) { props.onSave({ ...props.config, dataSource }); }
                    }}
                  >
                    <option value="live">{t("Client LoL")}</option>
                    <option value="mock">Mock / replay (dev)</option>
                  </select>
                )}
              </FieldRow>
            </Show>
            <FieldRow label={t("Chemin du lockfile LCU")}>
              {() => (
                <input
                  type="text" class={`${FIELD} w-72`} aria-label={t("Chemin du lockfile LCU")} placeholder={t("Détecté automatiquement")} value={props.config.lcuLockfilePath}
                  onChange={(event) => { props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() }); }}
                />
              )}
            </FieldRow>
            <MetaHealthList />
          </Show>
        </>
      )}
    </Section>
  );
}
