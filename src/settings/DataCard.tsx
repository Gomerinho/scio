import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AppConfig, DataSourceMode, DataSyncStatus, EloBracket } from "../shared/types";
import { MetaHealthList } from "./MetaHealthList";
import { Section } from "./Section";

function parseDataSourceMode(value: string): DataSourceMode | null {
  return value === "live" || value === "mock" ? value : null;
}

function parseEloBracket(value: string): EloBracket | null {
  return value === "emeraldPlus" || value === "gold" || value === "allRanks" ? value : null;
}

function PatchRow(props: {
  readonly status: DataSyncStatus | null;
  readonly syncing: boolean;
  readonly onSync: () => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
      <Show when={props.status} fallback={<span class="text-muted">{t("BDD patch : catalogue local intégré")}</span>}>
        {(status) => (
          <span class="text-base-content/75 tabular-nums">
            Patch {status().patch} · {status().itemCount} items · {status().augmentCount} augments
          </span>
        )}
      </Show>
      <button
        type="button"
        class="btn btn-sm btn-neutral border-frame text-base-content"
        disabled={props.syncing}
        onClick={() => { props.onSync(); }}
      >
        {props.syncing ? t("Synchronisation…") : t("Synchroniser le patch")}
      </button>
    </div>
  );
}

export function DataCard(props: {
  readonly config: AppConfig;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
}): JSX.Element {
  return (
    <Section title={t("Données")}>
      {() => (
        <>
          <label class="flex items-center justify-between gap-3">
            <span class="text-[13px] text-base-content/85">{t("Tranche Elo méta")}</span>
            <select
              class="select select-bordered select-sm w-44"
              value={props.config.eloBracket}
              onChange={(event) => {
                const eloBracket = parseEloBracket(event.currentTarget.value);
                if (eloBracket !== null) {
                  props.onSave({ ...props.config, eloBracket });
                }
              }}
            >
              <option value="emeraldPlus">Emerald+</option>
              <option value="gold">Gold</option>
              <option value="allRanks">All Ranks</option>
            </select>
          </label>
          <label class="flex flex-col gap-1.5">
            <span class="text-[13px] text-base-content/85">{t("Source de données LoL")}</span>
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
              <option value="live">Client LoL natif (LCU + Live API)</option>
              <Show when={import.meta.env.DEV || props.config.dataSource === "mock"}>
                <option value="mock">Serveur Mock / Replay (dev)</option>
              </Show>
            </select>
          </label>
          <label class="flex flex-col gap-1.5">
            <span class="text-[13px] text-base-content/85">{t("Chemin lockfile LCU (optionnel)")}</span>
            <input
              type="text"
              class="input input-bordered input-sm w-full"
              placeholder={t("Auto-détection Windows")}
              value={props.config.lcuLockfilePath}
              onChange={(event) => {
                props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() });
              }}
            />
          </label>
          <PatchRow status={props.patchStatus} syncing={props.syncingPatch} onSync={props.onSyncPatch} />
          <MetaHealthList />
        </>
      )}
    </Section>
  );
}
