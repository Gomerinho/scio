import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { AppConfig, DataSourceMode, DataSyncStatus, EloBracket } from "../shared/types";
import { MetaHealthList } from "./MetaHealthList";
import { Section } from "./Section";
import { FieldRow } from "./ToggleRow";

function parseDataSourceMode(value: string): DataSourceMode | null {
  return value === "live" || value === "mock" ? value : null;
}

function parseEloBracket(value: string): EloBracket | null {
  return value === "emeraldPlus" || value === "gold" || value === "allRanks" ? value : null;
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
                  if (eloBracket !== null) {
                    props.onSave({ ...props.config, eloBracket });
                  }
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
                {(status) => (
                  <span class="tabular-nums">
                    {status().itemCount} {t("objets")} · {status().augmentCount} {t("augments")}
                  </span>
                )}
              </Show>
            )}
          >
            {() => (
              <button
                type="button"
                class="btn btn-sm btn-neutral border-frame text-base-content"
                disabled={props.syncingPatch}
                onClick={() => { props.onSyncPatch(); }}
              >
                {props.syncingPatch ? t("Synchronisation…") : t("Synchroniser")}
              </button>
            )}
          </FieldRow>
        </>
      )}
    </Section>
  );
}

export function AdvancedCard(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const summary = (): string =>
    `${props.config.dataSource === "mock" ? t("Serveur mock") : t("Client LoL")} · ${
      props.config.lcuLockfilePath === "" ? t("lockfile auto") : t("lockfile personnalisé")
    }`;

  return (
    <section class="scio-panel flex flex-col gap-3.5 px-4" classList={{ "py-4": open(), "py-3": !open() }}>
      <button
        type="button"
        class="flex min-h-7 w-full items-center gap-2.5 text-left"
        aria-expanded={open()}
        onClick={() => { setOpen((prev) => !prev); }}
      >
        <h2 class="scio-label shrink-0">{t("Avancé et diagnostic")}</h2>
        <Show when={!open()}>
          <span class="min-w-0 truncate text-xs text-muted">{summary()}</span>
        </Show>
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
              if (dataSource !== null) {
                props.onSave({ ...props.config, dataSource });
              }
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
            onChange={(event) => {
              props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() });
            }}
          />
        </label>
        <MetaHealthList />
      </Show>
    </section>
  );
}
