import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { playObjectiveReminderTone } from "../shared/audio";
import { withGlobalOpacity } from "../shared/overlay-layout";
import type {
  AppConfig,
  DataSourceMode,
  DataSyncStatus,
  EloBracket,
} from "../shared/types";
import { WidgetLayoutSection } from "./WidgetLayoutSection";

function parseDataSourceMode(value: string): DataSourceMode | null {
  return value === "live" || value === "mock" ? value : null;
}

function parseEloBracket(value: string): EloBracket | null {
  return value === "emeraldPlus" || value === "gold" || value === "allRanks" ? value : null;
}

function DataSourceFields(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  return (
    <>
      <label class="flex flex-col gap-1.5">
        <span class="text-xs text-base-content/70">Tranche Elo méta</span>
        <select
          class="select select-bordered select-sm"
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
        <span class="text-xs text-base-content/70">Source de données LoL</span>
        <select
          class="select select-bordered select-sm"
          value={props.config.dataSource}
          onChange={(event) => {
            const dataSource = parseDataSourceMode(event.currentTarget.value);
            if (dataSource !== null) {
              props.onSave({ ...props.config, dataSource });
            }
          }}
        >
          <option value="live">Client LoL natif (LCU + Live API)</option>
          <option value="mock">Serveur Mock / Replay (dev)</option>
        </select>
      </label>

      <label class="flex flex-col gap-1.5">
        <span class="text-xs text-base-content/70">Chemin lockfile LCU (optionnel)</span>
        <input
          type="text"
          class="input input-bordered input-sm"
          placeholder="Auto-détection Windows"
          value={props.config.lcuLockfilePath}
          onChange={(event) => {
            props.onSave({ ...props.config, lcuLockfilePath: event.currentTarget.value.trim() });
          }}
        />
      </label>
    </>
  );
}

function OverlayFooterControls(props: {
  readonly autostart: boolean;
  readonly autoHideMainOnGameStart: boolean;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onToggleAutostart: (checked: boolean) => void;
  readonly onToggleAutoHideMain: (checked: boolean) => void;
  readonly onSyncPatch: () => void;
}): JSX.Element {
  return (
    <>
      <label class="label cursor-pointer justify-start gap-3 p-0">
        <input
          type="checkbox"
          class="checkbox checkbox-xs checkbox-primary"
          checked={props.autoHideMainOnGameStart}
          onChange={(e) => { props.onToggleAutoHideMain(e.currentTarget.checked); }}
        />
        <span class="text-[13px] text-base-content/85">
          Masquer automatiquement la fenêtre principale au lancement d&apos;une partie
        </span>
      </label>

      <label class="label cursor-pointer justify-start gap-3 p-0">
        <input
          type="checkbox"
          class="checkbox checkbox-xs checkbox-primary"
          checked={props.autostart}
          onChange={(e) => { props.onToggleAutostart(e.currentTarget.checked); }}
        />
        <span class="text-[13px] text-base-content/85">Lancer Scio au démarrage de Windows</span>
      </label>

      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-base-300 pt-2.5 text-xs">
        <Show
          when={props.patchStatus}
          fallback={<span class="text-base-content/60">BDD patch : catalogue local intégré</span>}
        >
          {(status) => (
            <span class="text-base-content/75 tabular-nums">
              Patch {status().patch} • {status().itemCount} items • {status().augmentCount} augments
            </span>
          )}
        </Show>
        <button type="button" class="btn btn-xs btn-outline" disabled={props.syncingPatch} onClick={() => { props.onSyncPatch(); }}>
          {props.syncingPatch ? "Sync…" : "Synchroniser le patch"}
        </button>
      </div>
    </>
  );
}

function SoundAlertsRow(props: {
  readonly enabled: boolean;
  readonly onToggle: (checked: boolean) => void;
}): JSX.Element {
  return (
    <div class="flex items-center justify-between gap-2">
      <label class="label cursor-pointer justify-start gap-2.5 p-0">
        <input
          type="checkbox"
          class="checkbox checkbox-xs checkbox-primary"
          checked={props.enabled}
          onChange={(event) => {
            props.onToggle(event.currentTarget.checked);
          }}
        />
        <span class="text-[13px] text-base-content/85">Alertes sonores timers (60s / 30s / 10s)</span>
      </label>
      <button
        type="button"
        class="btn btn-xs btn-ghost"
        onClick={() => {
          playObjectiveReminderTone("t30");
        }}
      >
        Tester
      </button>
    </div>
  );
}

export function OverlaySettingsCard(props: {
  readonly config: AppConfig;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
}): JSX.Element {
  return (
    <div class="scio-panel">
      <div class="flex flex-col gap-3 p-4">
        <h2 class="scio-label">{t("Overlay & Affichage")}</h2>
        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70 tabular-nums">
            Opacité globale overlay ({Math.round(props.config.overlay.opacity * 100)} %)
          </span>
          <input
            type="range"
            min="0.35"
            max="1"
            step="0.01"
            value={props.config.overlay.opacity}
            class="range range-xs range-primary"
            onInput={(event) => {
              props.onSave({
                ...props.config,
                overlay: withGlobalOpacity(props.config.overlay, Number(event.currentTarget.value)),
              });
            }}
          />
        </label>
        <WidgetLayoutSection config={props.config} onSave={props.onSave} />
        <label class="label cursor-pointer justify-start gap-2.5 p-0">
          <input
            type="checkbox"
            class="checkbox checkbox-xs checkbox-primary"
            checked={props.config.overlay.adaptiveHud}
            onChange={(event) => {
              props.onSave({
                ...props.config,
                overlay: { ...props.config.overlay, adaptiveHud: event.currentTarget.checked },
              });
            }}
          />
          <span class="text-[13px] text-base-content/85">HUD adaptatif (atténue les widgets secondaires en combat)</span>
        </label>
        <SoundAlertsRow
          enabled={props.config.overlay.soundAlerts}
          onToggle={(soundAlerts) => {
            props.onSave({ ...props.config, overlay: { ...props.config.overlay, soundAlerts } });
          }}
        />
        <DataSourceFields config={props.config} onSave={props.onSave} />
        <OverlayFooterControls
          autostart={props.config.autostart}
          autoHideMainOnGameStart={props.config.autoHideMainOnGameStart}
          patchStatus={props.patchStatus}
          syncingPatch={props.syncingPatch}
          onToggleAutostart={(autostart) => {
            props.onSave({ ...props.config, autostart });
          }}
          onToggleAutoHideMain={(autoHideMainOnGameStart) => {
            props.onSave({ ...props.config, autoHideMainOnGameStart });
          }}
          onSyncPatch={props.onSyncPatch}
        />
      </div>
    </div>
  );
}
