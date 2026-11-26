import { createSignal, Show, type JSX } from "solid-js";

import type { AiConfig, AiProvider, HotkeyConfig, SecretStatus } from "../shared/types";
import { HotkeysSection } from "./HotkeysSection";

const DEFAULT_MODELS: Readonly<Record<AiProvider, string>> = {
  geminiFlashLite: "gemini-2.5-flash-lite",
  openAiCompatible: "llama-3.3-70b-versatile",
  jev: "jev-1",
  off: "",
};

interface AiHotkeysCardProps {
  readonly ai: AiConfig;
  readonly hotkeys: HotkeyConfig;
  readonly secretStatus: SecretStatus;
  readonly onChangeAi: (next: AiConfig) => void;
  readonly onChangeHotkeys: (next: HotkeyConfig) => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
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

function secretInfoForProvider(
  provider: AiProvider,
  status: SecretStatus,
): { readonly configured: boolean; readonly hint: string } {
  if (provider === "geminiFlashLite") {
    return { configured: status.geminiConfigured, hint: status.geminiHint };
  }
  if (provider === "openAiCompatible") {
    return { configured: status.openAiConfigured, hint: status.openAiHint };
  }
  if (provider === "jev") {
    return { configured: status.jevConfigured, hint: status.jevHint };
  }
  return { configured: false, hint: "" };
}

function ApiKeyInputRow(props: {
  readonly provider: AiProvider;
  readonly configured: boolean;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}): JSX.Element {
  const [draft, setDraft] = createSignal("");
  return (
    <div class="flex gap-1.5">
      <input
        type="password"
        class="input input-bordered input-xs flex-1"
        placeholder="Coller la clé API (jamais écrite dans config.toml)"
        value={draft()}
        onInput={(event) => {
          setDraft(event.currentTarget.value);
        }}
      />
      <button
        type="button"
        class="btn btn-xs btn-primary"
        disabled={draft().trim().length === 0}
        onClick={() => {
          props.onSaveApiKey(props.provider, draft());
          setDraft("");
        }}
      >
        Enregistrer
      </button>
      <Show when={props.configured}>
        <button
          type="button"
          class="btn btn-xs btn-ghost text-error"
          onClick={() => {
            props.onClearApiKey(props.provider);
          }}
        >
          Effacer
        </button>
      </Show>
    </div>
  );
}

function ProviderCredentialsBox(props: {
  readonly ai: AiConfig;
  readonly secretStatus: SecretStatus;
  readonly onChangeAi: (next: AiConfig) => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}): JSX.Element {
  const info = (): { readonly configured: boolean; readonly hint: string } =>
    secretInfoForProvider(props.ai.provider, props.secretStatus);

  return (
    <div class="space-y-2 rounded-box bg-base-100 p-3 border border-base-300">
      <div class="flex items-center justify-between text-xs">
        <span class="text-base-content/75">Clé API (stockage local protégé)</span>
        <Show
          when={info().configured}
          fallback={<span class="badge badge-ghost badge-xs">Non configurée</span>}
        >
          <span class="badge badge-success badge-xs tabular-nums">Active ({info().hint})</span>
        </Show>
      </div>
      <ApiKeyInputRow
        provider={props.ai.provider}
        configured={info().configured}
        onSaveApiKey={props.onSaveApiKey}
        onClearApiKey={props.onClearApiKey}
      />
      <label class="flex flex-col gap-1">
        <span class="text-[11px] text-base-content/70">Modèle</span>
        <input
          type="text"
          class="input input-bordered input-xs"
          placeholder={DEFAULT_MODELS[props.ai.provider]}
          value={props.ai.model}
          onChange={(event) => {
            props.onChangeAi({ ...props.ai, model: event.currentTarget.value.trim() });
          }}
        />
      </label>
      <Show when={props.ai.provider !== "geminiFlashLite"}>
        <label class="flex flex-col gap-1">
          <span class="text-[11px] text-base-content/70">URL API custom (optionnel)</span>
          <input
            type="url"
            class="input input-bordered input-xs"
            placeholder="https://api.groq.com/openai/v1"
            value={props.ai.baseUrl}
            onChange={(event) => {
              props.onChangeAi({ ...props.ai, baseUrl: event.currentTarget.value.trim() });
            }}
          />
        </label>
      </Show>
    </div>
  );
}

export function AiHotkeysCard(props: AiHotkeysCardProps): JSX.Element {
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
            value={props.ai.provider}
            onChange={(event) => {
              const provider = parseAiProvider(event.currentTarget.value);
              if (provider !== null) {
                const model =
                  props.ai.model.trim().length > 0 ? props.ai.model : DEFAULT_MODELS[provider];
                props.onChangeAi({ ...props.ai, provider, model });
              }
            }}
          >
            <option value="off">Désactivée (100 % Rust local)</option>
            <option value="geminiFlashLite">Gemini Flash-Lite (Free Tier)</option>
            <option value="openAiCompatible">OpenAI-compatible (Groq / Cerebras)</option>
            <option value="jev">Jev (TypeSafe AI)</option>
          </select>
        </label>

        <Show when={props.ai.provider !== "off"}>
          <ProviderCredentialsBox
            ai={props.ai}
            secretStatus={props.secretStatus}
            onChangeAi={props.onChangeAi}
            onSaveApiKey={props.onSaveApiKey}
            onClearApiKey={props.onClearApiKey}
          />
        </Show>

        <label class="flex flex-col gap-1.5">
          <span class="text-xs text-base-content/70 tabular-nums">
            Plafond d&apos;appels par partie ({props.ai.maxCallsPerGame})
          </span>
          <input
            type="range"
            min="2"
            max="12"
            step="1"
            value={props.ai.maxCallsPerGame}
            class="range range-xs range-secondary"
            onInput={(event) => {
              props.onChangeAi({
                ...props.ai,
                maxCallsPerGame: Number(event.currentTarget.value),
              });
            }}
          />
        </label>

        <HotkeysSection hotkeys={props.hotkeys} onChange={props.onChangeHotkeys} />
      </div>
    </div>
  );
}
