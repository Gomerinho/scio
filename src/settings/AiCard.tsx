import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AiConfig, AiProvider, SecretStatus } from "../shared/types";
import { Section } from "./Section";
import { FieldRow } from "./ToggleRow";

const DEFAULT_MODELS: Readonly<Record<AiProvider, string>> = {
  geminiFlashLite: "gemini-2.5-flash-lite",
  openAiCompatible: "llama-3.3-70b-versatile",
  jev: "jev-1",
  off: "",
};

interface AiCardProps {
  readonly ai: AiConfig;
  readonly secretStatus: SecretStatus;
  readonly onChangeAi: (next: AiConfig) => void;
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

function ApiKeyField(props: {
  readonly provider: AiProvider;
  readonly status: SecretStatus;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}): JSX.Element {
  const [draft, setDraft] = createSignal("");
  const info = (): { readonly configured: boolean; readonly hint: string } => secretInfoForProvider(props.provider, props.status);
  return (
    <div class="flex flex-col gap-1.5">
      <span class="flex items-center justify-between gap-2 text-[12.5px] text-base-content/70">
        {t("Clé API")}
        <span class="text-xs text-muted tabular-nums">
          {info().configured ? `${t("Enregistrée")} · ${info().hint}` : t("Aucune clé")}
        </span>
      </span>
      <div class="flex gap-2">
        <input
          type="password"
          class="input input-bordered input-sm min-w-0 flex-1"
          aria-label={t("Clé API")}
          placeholder={t("Colle ta clé (jamais écrite dans config.toml)")}
          value={draft()}
          onInput={(event) => { setDraft(event.currentTarget.value); }}
        />
        <button
          type="button"
          class="btn btn-sm btn-neutral border-frame text-base-content"
          disabled={draft().trim().length === 0}
          onClick={() => {
            props.onSaveApiKey(props.provider, draft());
            setDraft("");
          }}
        >
          {t("Enregistrer")}
        </button>
        <Show when={info().configured}>
          <button type="button" class="btn btn-sm btn-ghost text-error" onClick={() => { props.onClearApiKey(props.provider); }}>
            {t("Effacer")}
          </button>
        </Show>
      </div>
    </div>
  );
}

function TextField(props: {
  readonly label: string;
  readonly type: "text" | "url";
  readonly value: string;
  readonly placeholder: string;
  readonly onChange: (value: string) => void;
}): JSX.Element {
  return (
    <label class="flex flex-col gap-1.5">
      <span class="text-[12.5px] text-base-content/70">{props.label}</span>
      <input
        type={props.type}
        class="input input-bordered input-sm w-full"
        placeholder={props.placeholder}
        value={props.value}
        onChange={(event) => { props.onChange(event.currentTarget.value.trim()); }}
      />
    </label>
  );
}

export function AiCard(props: AiCardProps): JSX.Element {
  const [calls, setCalls] = createSignal<number | null>(null);
  return (
    <Section title={t("Second avis IA")}>
      {() => (
        <>
          <FieldRow
            label={() => t("Fournisseur")}
            sub={props.ai.provider === "off" ? () => t("Scio calcule tout en local. Une IA peut ajouter un avis court sur tes achats.") : undefined}
          >
            {() => (
              <select
                class="select select-bordered select-sm w-52"
                aria-label={t("Fournisseur")}
                value={props.ai.provider}
                onChange={(event) => {
                  const provider = parseAiProvider(event.currentTarget.value);
                  if (provider !== null) {
                    const model = props.ai.model.trim().length > 0 ? props.ai.model : DEFAULT_MODELS[provider];
                    props.onChangeAi({ ...props.ai, provider, model });
                  }
                }}
              >
                <option value="off">{t("Désactivée")}</option>
                <option value="geminiFlashLite">Gemini Flash-Lite</option>
                <option value="openAiCompatible">{t("Compatible OpenAI (Groq, Cerebras)")}</option>
                <option value="jev">Jev</option>
              </select>
            )}
          </FieldRow>
          <Show when={props.ai.provider !== "off"}>
            <TextField
              label={t("Modèle")}
              type="text"
              value={props.ai.model}
              placeholder={DEFAULT_MODELS[props.ai.provider]}
              onChange={(model) => { props.onChangeAi({ ...props.ai, model }); }}
            />
            <ApiKeyField
              provider={props.ai.provider}
              status={props.secretStatus}
              onSaveApiKey={props.onSaveApiKey}
              onClearApiKey={props.onClearApiKey}
            />
            <Show when={props.ai.provider !== "geminiFlashLite"}>
              <TextField
                label={t("URL de l'API (optionnel)")}
                type="url"
                value={props.ai.baseUrl}
                placeholder="https://api.groq.com/openai/v1"
                onChange={(baseUrl) => { props.onChangeAi({ ...props.ai, baseUrl }); }}
              />
            </Show>
            <label class="flex flex-col gap-1.5">
              <span class="flex items-center justify-between text-[12.5px] text-base-content/70">
                {t("Appels maximum par partie")}
                <b class="font-semibold text-base-content tabular-nums">{calls() ?? props.ai.maxCallsPerGame}</b>
              </span>
              <input
                type="range"
                min="2"
                max="12"
                step="1"
                value={props.ai.maxCallsPerGame}
                class="range range-xs"
                onInput={(event) => { setCalls(Number(event.currentTarget.value)); }}
                onChange={(event) => {
                  setCalls(null);
                  props.onChangeAi({ ...props.ai, maxCallsPerGame: Number(event.currentTarget.value) });
                }}
              />
            </label>
          </Show>
        </>
      )}
    </Section>
  );
}
