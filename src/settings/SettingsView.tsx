import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AiConfig, AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/updater";
import { AdvancedCard, MetaCard } from "./DataCard";
import { FieldRow, Section, ToggleRow } from "./ToggleRow";

const DEFAULT_MODELS: Readonly<Record<AiProvider, string>> = {
  geminiFlashLite: "gemini-2.5-flash-lite", openAiCompatible: "llama-3.3-70b-versatile", jev: "jev-1", off: "",
};

function parseAiProvider(value: string): AiProvider | null {
  return value === "off" || value === "geminiFlashLite" || value === "openAiCompatible" || value === "jev" ? value : null;
}

function secretInfoForProvider(provider: AiProvider, status: SecretStatus): { readonly configured: boolean; readonly hint: string } {
  if (provider === "geminiFlashLite") { return { configured: status.geminiConfigured, hint: status.geminiHint }; }
  if (provider === "openAiCompatible") { return { configured: status.openAiConfigured, hint: status.openAiHint }; }
  return provider === "jev" ? { configured: status.jevConfigured, hint: status.jevHint } : { configured: false, hint: "" };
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
        <span class="text-xs text-muted tabular-nums">{info().configured ? `${t("Enregistrée")} · ${info().hint}` : t("Aucune clé")}</span>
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
          onClick={() => { props.onSaveApiKey(props.provider, draft()); setDraft(""); }}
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

function AiCard(props: {
  readonly ai: AiConfig;
  readonly secretStatus: SecretStatus;
  readonly onChangeAi: (next: AiConfig) => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}): JSX.Element {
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
            <TextField label={t("Modèle")} type="text" value={props.ai.model} placeholder={DEFAULT_MODELS[props.ai.provider]} onChange={(model) => { props.onChangeAi({ ...props.ai, model }); }} />
            <ApiKeyField provider={props.ai.provider} status={props.secretStatus} onSaveApiKey={props.onSaveApiKey} onClearApiKey={props.onClearApiKey} />
            <Show when={props.ai.provider !== "geminiFlashLite"}>
              <TextField label={t("URL de l'API (optionnel)")} type="url" value={props.ai.baseUrl} placeholder="https://api.groq.com/openai/v1" onChange={(baseUrl) => { props.onChangeAi({ ...props.ai, baseUrl }); }} />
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
                onChange={(event) => { setCalls(null); props.onChangeAi({ ...props.ai, maxCallsPerGame: Number(event.currentTarget.value) }); }}
              />
            </label>
          </Show>
        </>
      )}
    </Section>
  );
}

export function SettingsView(props: {
  readonly config: AppConfig;
  readonly secretStatus: SecretStatus;
  readonly updater: Updater;
  readonly patchStatus: DataSyncStatus | null;
  readonly syncingPatch: boolean;
  readonly onSave: (next: AppConfig) => void;
  readonly onSyncPatch: () => void;
  readonly onSaveApiKey: (provider: AiProvider, key: string) => void;
  readonly onClearApiKey: (provider: AiProvider) => void;
}): JSX.Element {
  return (
    <div class="grid items-start gap-3.5 lg:grid-cols-2">
      <div class="space-y-3.5">
        <Section title={t("Général")}>
          {() => (
            <>
              <FieldRow label={() => t("Langue")}>
                {() => (
                  <select
                    class="select select-bordered select-sm w-44"
                    aria-label={t("Langue")}
                    value={props.config.language}
                    onChange={(event) => { props.onSave({ ...props.config, language: event.currentTarget.value === "en" ? "en" : "fr" }); }}
                  >
                    <option value="fr">Français</option>
                    <option value="en">English</option>
                  </select>
                )}
              </FieldRow>
              <ToggleRow label={t("Lancer Scio au démarrage de Windows")} checked={props.config.autostart} onChange={(autostart) => { props.onSave({ ...props.config, autostart }); }} />
              <ToggleRow label={t("Masquer la fenêtre au lancement d'une partie")} sub={t("L'overlay reste affiché.")} checked={props.config.autoHideMainOnGameStart} onChange={(autoHideMainOnGameStart) => { props.onSave({ ...props.config, autoHideMainOnGameStart }); }} />
            </>
          )}
        </Section>
        <MetaCard config={props.config} patchStatus={props.patchStatus} syncingPatch={props.syncingPatch} onSave={props.onSave} onSyncPatch={props.onSyncPatch} />
        <Section title={t("Mises à jour")}>
          {() => (
            <>
              <FieldRow label={() => <span class="tabular-nums">{t("Version")} {props.updater.currentVersion()}</span>} sub={() => props.updater.message()}>
                {() => (
                  <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" disabled={props.updater.busy() || !props.updater.allowed()} onClick={() => void props.updater.check()}>
                    {props.updater.busy() ? t("Recherche…") : t("Rechercher")}
                  </button>
                )}
              </FieldRow>
              <ToggleRow label={t("Rechercher au démarrage")} sub={t("Jamais pendant une partie.")} checked={props.config.autoCheckUpdates} onChange={(autoCheckUpdates) => { props.onSave({ ...props.config, autoCheckUpdates }); }} />
            </>
          )}
        </Section>
      </div>
      <div class="space-y-3.5">
        <AiCard ai={props.config.ai} secretStatus={props.secretStatus} onChangeAi={(ai) => { props.onSave({ ...props.config, ai }); }} onSaveApiKey={props.onSaveApiKey} onClearApiKey={props.onClearApiKey} />
        <AdvancedCard config={props.config} onSave={props.onSave} />
      </div>
    </div>
  );
}
