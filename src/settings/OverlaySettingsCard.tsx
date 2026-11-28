import { For, Show, type JSX } from "solid-js";

import { playObjectiveReminderTone } from "../shared/audio";
import { formatWidgetLabel } from "../shared/format";
import { DEFAULT_WIDGET_LAYOUTS } from "../shared/ipc";
import type {
  AppConfig,
  DataSourceMode,
  DataSyncStatus,
  EloBracket,
  OverlayWidget,
  WidgetLayout,
} from "../shared/types";

const ALL_WIDGETS: readonly OverlayWidget[] = [
  "goldDiff",
  "objectives",
  "items",
  "summoners",
  "mayhem",
];

function parseDataSourceMode(value: string): DataSourceMode | null {
  return value === "live" || value === "mock" ? value : null;
}

function parseEloBracket(value: string): EloBracket | null {
  return value === "emeraldPlus" || value === "gold" || value === "allRanks" ? value : null;
}

function applyGlobalOpacity(
  widgets: Readonly<Record<OverlayWidget, WidgetLayout>>,
  opacity: number,
): Record<OverlayWidget, WidgetLayout> {
  return {
    goldDiff: { ...widgets.goldDiff, opacity },
    objectives: { ...widgets.objectives, opacity },
    items: { ...widgets.items, opacity },
    summoners: { ...widgets.summoners, opacity },
    mayhem: { ...widgets.mayhem, opacity },
  };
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

function WidgetTogglesSection(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  const toggleWidget = (widget: OverlayWidget): void => {
    const enabled = props.config.overlay.enabledWidgets.includes(widget);
    const enabledWidgets = enabled
      ? props.config.overlay.enabledWidgets.filter((entry) => entry !== widget)
      : [...props.config.overlay.enabledWidgets, widget];
    props.onSave({ ...props.config, overlay: { ...props.config.overlay, enabledWidgets } });
  };

  return (
    <div class="space-y-1.5">
      <div class="flex items-center justify-between">
        <span class="text-xs text-base-content/70">Widgets actifs</span>
        <button
          type="button"
          class="btn btn-xs btn-ghost"
          onClick={() => {
            props.onSave({
              ...props.config,
              overlay: { ...props.config.overlay, widgets: DEFAULT_WIDGET_LAYOUTS },
            });
          }}
        >
          Réinitialiser positions
        </button>
      </div>
      <div class="flex flex-wrap gap-2">
        <For each={ALL_WIDGETS}>
          {(widget) => (
            <label class="label cursor-pointer gap-1.5 rounded bg-base-100 px-2 py-1 border border-base-300">
              <input
                type="checkbox"
                class="checkbox checkbox-xs checkbox-primary"
                checked={props.config.overlay.enabledWidgets.includes(widget)}
                onChange={() => {
                  toggleWidget(widget);
                }}
              />
              <span class="text-xs">{formatWidgetLabel(widget)}</span>
            </label>
          )}
        </For>
      </div>
    </div>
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
          class="checkbox checkbox-sm checkbox-primary"
          checked={props.autoHideMainOnGameStart}
          onChange={(e) => { props.onToggleAutoHideMain(e.currentTarget.checked); }}
        />
        <span class="label-text text-sm">
          Masquer automatiquement la fenêtre principale au lancement d&apos;une partie
        </span>
      </label>

      <label class="label cursor-pointer justify-start gap-3 p-0">
        <input
          type="checkbox"
          class="checkbox checkbox-sm checkbox-primary"
          checked={props.autostart}
          onChange={(e) => { props.onToggleAutostart(e.currentTarget.checked); }}
        />
        <span class="label-text text-sm">Lancer Scio au démarrage de Windows</span>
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
          class="checkbox checkbox-sm checkbox-primary"
          checked={props.enabled}
          onChange={(event) => {
            props.onToggle(event.currentTarget.checked);
          }}
        />
        <span class="label-text text-sm">Alertes sonores timers (60s / 30s / 10s)</span>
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
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <h2 class="text-sm font-semibold uppercase tracking-wider text-base-content/70">
          Overlay &amp; Affichage
        </h2>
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
              const opacity = Number(event.currentTarget.value);
              props.onSave({
                ...props.config,
                overlay: {
                  ...props.config.overlay,
                  opacity,
                  widgets: applyGlobalOpacity(props.config.overlay.widgets, opacity),
                },
              });
            }}
          />
        </label>
        <WidgetTogglesSection config={props.config} onSave={props.onSave} />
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
