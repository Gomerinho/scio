import { type JSX } from "solid-js";

import type { AiProvider, AppConfig, DataSourceMode, EloBracket } from "../shared/types";

interface SettingsViewProps {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}

function parseDataSourceMode(value: string): DataSourceMode | null {
  switch (value) {
    case "live":
    case "mock":
      return value;
    default:
      return null;
  }
}

function parseEloBracket(value: string): EloBracket | null {
  switch (value) {
    case "emeraldPlus":
    case "gold":
    case "allRanks":
      return value;
    default:
      return null;
  }
}

function parseAiProvider(value: string): AiProvider | null {
  switch (value) {
    case "off":
    case "geminiFlashLite":
    case "openAiCompatible":
    case "jev":
      return value;
    default:
      return null;
  }
}

function DataSourceFields(props: SettingsViewProps): JSX.Element {
  return (
    <>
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

function OverlaySettingsCard(props: SettingsViewProps): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <h2 class="text-sm font-semibold uppercase tracking-wider text-base-content/70">
          Overlay &amp; Affichage
        </h2>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70 tabular-nums">
            Opacité overlay ({Math.round(props.config.overlay.opacity * 100)} %)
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
                overlay: {
                  ...props.config.overlay,
                  opacity: Number(event.currentTarget.value),
                },
              });
            }}
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70">Tranche Elo de référence</span>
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

        <DataSourceFields config={props.config} onSave={props.onSave} />

        <label class="label cursor-pointer justify-start gap-3">
          <input
            type="checkbox"
            class="checkbox checkbox-sm checkbox-primary"
            checked={props.config.autostart}
            onChange={(event) => {
              props.onSave({ ...props.config, autostart: event.currentTarget.checked });
            }}
          />
          <span class="label-text text-sm">Lancer Scio au démarrage de Windows</span>
        </label>
      </div>
    </div>
  );
}

function AiSettingsCard(props: SettingsViewProps): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <h2 class="text-sm font-semibold uppercase tracking-wider text-base-content/70">
          Couche IA Rapide (Second Avis)
        </h2>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70">Fournisseur IA</span>
          <select
            class="select select-bordered select-sm"
            value={props.config.ai.provider}
            onChange={(event) => {
              const provider = parseAiProvider(event.currentTarget.value);
              if (provider !== null) {
                props.onSave({ ...props.config, ai: { ...props.config.ai, provider } });
              }
            }}
          >
            <option value="off">Désactivée (100 % Rust local)</option>
            <option value="geminiFlashLite">Gemini Flash-Lite (Free Tier)</option>
            <option value="openAiCompatible">OpenAI-compatible (Groq / Cerebras)</option>
            <option value="jev">Jev (TypeSafe AI)</option>
          </select>
        </label>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70 tabular-nums">
            Plafond d&apos;appels par partie ({props.config.ai.maxCallsPerGame})
          </span>
          <input
            type="range"
            min="2"
            max="12"
            step="1"
            value={props.config.ai.maxCallsPerGame}
            class="range range-xs range-secondary"
            onInput={(event) => {
              props.onSave({
                ...props.config,
                ai: { ...props.config.ai, maxCallsPerGame: Number(event.currentTarget.value) },
              });
            }}
          />
        </label>

        <div class="text-xs text-base-content/60">
          Raccourcis : {props.config.hotkeys.toggleOverlay} (Afficher) •{" "}
          {props.config.hotkeys.editLayout} (Éditer) • {props.config.hotkeys.interactiveUnlock}{" "}
          (Interagir)
        </div>
      </div>
    </div>
  );
}

export function SettingsView(props: SettingsViewProps): JSX.Element {
  return (
    <div class="grid gap-4 md:grid-cols-2">
      <OverlaySettingsCard config={props.config} onSave={props.onSave} />
      <AiSettingsCard config={props.config} onSave={props.onSave} />
    </div>
  );
}
