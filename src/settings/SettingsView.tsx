import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AiConfig, AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/store";
import { AdvancedCard, MetaCard } from "./DataCard";
import { FieldRow, Section, StackedField, ToggleRow } from "./ToggleRow";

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
    <div class="flex items-end gap-2">
      <div class="min-w-0 flex-1">
        <StackedField label={t("Clé API")} aside={info().configured ? `${t("Enregistrée")}, ${info().hint}` : t("Aucune clé")}>
          {() => (
            <input
              type="password" class="scio-field w-full" placeholder={t("Colle ta clé (jamais écrite dans config.toml)")} value={draft()}
              onInput={(event) => { setDraft(event.currentTarget.value); }}
            />
          )}
        </StackedField>
      </div>
      <button type="button" class="btn h-9" disabled={draft().trim().length === 0} onClick={() => { props.onSaveApiKey(props.provider, draft()); setDraft(""); }}>{t("Enregistrer")}</button>
      <Show when={info().configured}>
        <button type="button" class="btn h-9 text-error" onClick={() => { props.onClearApiKey(props.provider); }}>{t("Effacer")}</button>
      </Show>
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
    <StackedField label={props.label}>
      {() => <input type={props.type} class="scio-field w-full" placeholder={props.placeholder} value={props.value} onChange={(event) => { props.onChange(event.currentTarget.value.trim()); }} />}
    </StackedField>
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
                class="scio-field w-52"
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
            <StackedField label={t("Appels maximum par partie")} aside={calls() ?? props.ai.maxCallsPerGame}>
              {() => (
                <input
                  type="range" min="2" max="12" step="1" value={props.ai.maxCallsPerGame} class="scio-range"
                  onInput={(event) => { setCalls(Number(event.currentTarget.value)); }}
                  onChange={(event) => { setCalls(null); props.onChangeAi({ ...props.ai, maxCallsPerGame: Number(event.currentTarget.value) }); }}
                />
              )}
            </StackedField>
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
  const headline = (): string => {
    const patch = props.patchStatus === null ? t("catalogue local intégré") : `${t("données du patch")} ${props.patchStatus.patch}`;
    return `Scio ${props.updater.currentVersion()}, ${patch}`;
  };
  return (
    <div class="space-y-12">
      <h2 class="text-title">{headline()}</h2>
      <Section title={t("Général")}>
        {() => (
          <>
            <FieldRow label={() => t("Langue")}>
              {() => (
                <select
                  class="scio-field w-52"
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
            <FieldRow label={() => <>{t("Version")} {props.updater.currentVersion()}</>} sub={() => props.updater.message()}>
              {() => (
                <button type="button" class="btn h-9" disabled={props.updater.busy() || !props.updater.allowed()} onClick={() => void props.updater.check()}>
                  {props.updater.busy() ? t("Recherche…") : t("Rechercher")}
                </button>
              )}
            </FieldRow>
            <ToggleRow label={t("Rechercher au démarrage")} sub={t("Jamais pendant une partie.")} checked={props.config.autoCheckUpdates} onChange={(autoCheckUpdates) => { props.onSave({ ...props.config, autoCheckUpdates }); }} />
          </>
        )}
      </Section>
      <AiCard ai={props.config.ai} secretStatus={props.secretStatus} onChangeAi={(ai) => { props.onSave({ ...props.config, ai }); }} onSaveApiKey={props.onSaveApiKey} onClearApiKey={props.onClearApiKey} />
      <AdvancedCard config={props.config} onSave={props.onSave} />
    </div>
  );
}
