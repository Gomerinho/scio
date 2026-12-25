import { createSignal, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { AiConfig, AiProvider, AppConfig, DataSyncStatus, SecretStatus } from "../shared/types";
import type { Updater } from "../shared/store";
import { AdvancedCard, MetaCard } from "./DataCard";
import { BUTTON, FIELD, FieldRow, Section, ToggleRow } from "./ToggleRow";

const DEFAULT_MODELS: Readonly<Record<AiProvider, string>> = {
  geminiFlashLite: "gemini-2.5-flash-lite", openAiCompatible: "llama-3.3-70b-versatile", jev: "jev-1", off: "",
};
const DEFAULT_URLS: Readonly<Record<AiProvider, string>> = {
  geminiFlashLite: "https://generativelanguage.googleapis.com/v1beta", openAiCompatible: "https://api.groq.com/openai/v1", jev: "https://api.typesafe.ai/v1/systemone", off: "",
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
  const [visible, setVisible] = createSignal(false);
  const [replacing, setReplacing] = createSignal(false);
  const info = (): { readonly configured: boolean; readonly hint: string } => secretInfoForProvider(props.provider, props.status);
  const closeEditor = (): void => { setDraft(""); setVisible(false); setReplacing(false); };
  return (
    <FieldRow
      label={t("Clé API")}
      sub={() => (
        <Show when={info().configured} fallback={<span class="text-warning">{t("Aucune clé, l'IA ne répondra pas.")}</span>}>
          {t("Enregistrée")}, {info().hint}
        </Show>
      )}
    >
      {() => (
        <Show
          when={!info().configured || replacing()}
          fallback={
            <div class="flex gap-2">
              <button type="button" class={BUTTON} onClick={() => { setReplacing(true); }}>{t("Remplacer")}</button>
              <button type="button" class={`${BUTTON} text-error`} onClick={() => { props.onClearApiKey(props.provider); }}>{t("Effacer")}</button>
            </div>
          }
        >
          <form class="flex gap-2" onSubmit={(event) => { event.preventDefault(); props.onSaveApiKey(props.provider, draft()); closeEditor(); }}>
            <div class={`${FIELD} flex w-60 items-center gap-2 outline-offset-2 outline-signal has-[input:focus-visible]:outline-2`}>
              <input
                ref={(el) => { if (replacing()) { queueMicrotask(() => { el.focus(); }); } }}
                type={visible() ? "text" : "password"} class="min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted" autocomplete="off" spellcheck={false}
                aria-label={t("Clé API")} placeholder={t("Colle ta clé")} value={draft()} onInput={(event) => { setDraft(event.currentTarget.value); }}
              />
              <button type="button" class="text-xs text-muted hover:text-base-content" onClick={() => { setVisible((prev) => !prev); }}>{visible() ? t("Masquer") : t("Afficher")}</button>
            </div>
            <button type="submit" class={BUTTON} disabled={draft().trim().length === 0}>{t("Enregistrer")}</button>
            <Show when={info().configured}><button type="button" class={BUTTON} onClick={closeEditor}>{t("Annuler")}</button></Show>
          </form>
        </Show>
      )}
    </FieldRow>
  );
}

function TextField(props: {
  readonly label: string;
  readonly sub?: () => JSX.Element;
  readonly type: "text" | "url";
  readonly value: string;
  readonly placeholder: string;
  readonly onChange: (value: string) => void;
}): JSX.Element {
  return (
    <FieldRow label={props.label} sub={props.sub}>
      {() => <input type={props.type} class={`${FIELD} w-72`} aria-label={props.label} placeholder={props.placeholder} value={props.value} onChange={(event) => { props.onChange(event.currentTarget.value.trim()); }} />}
    </FieldRow>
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
    <Section title={t("Avis IA")}>
      {() => (
        <>
          <FieldRow label={t("Fournisseur")} sub={() => t("Un second avis sur tes achats et tes augments, avec ta propre clé API.")}>
            {() => (
              <select
                class={`${FIELD} w-52`}
                aria-label={t("Fournisseur")}
                value={props.ai.provider}
                onChange={(event) => {
                  const provider = parseAiProvider(event.currentTarget.value);
                  if (provider !== null) { props.onChangeAi({ ...props.ai, provider, model: DEFAULT_MODELS[provider], baseUrl: "" }); }
                }}
              >
                <option value="off">{t("Désactivé")}</option>
                <option value="geminiFlashLite">Gemini Flash-Lite</option>
                <option value="openAiCompatible">{t("Compatible OpenAI")}</option>
                <option value="jev">Jev</option>
              </select>
            )}
          </FieldRow>
          <Show when={props.ai.provider === "off" ? null : props.ai.provider} keyed>
            {(provider) => (
              <>
                <ApiKeyField provider={provider} status={props.secretStatus} onSaveApiKey={props.onSaveApiKey} onClearApiKey={props.onClearApiKey} />
                <TextField label={t("Modèle")} type="text" value={props.ai.model} placeholder={DEFAULT_MODELS[provider]} onChange={(model) => { props.onChangeAi({ ...props.ai, model }); }} />
                <Show when={provider !== "geminiFlashLite" || props.ai.baseUrl !== ""}>
                  <TextField label={t("URL de l'API")} sub={() => t("Facultative.")} type="url" value={props.ai.baseUrl} placeholder={DEFAULT_URLS[provider]} onChange={(baseUrl) => { props.onChangeAi({ ...props.ai, baseUrl }); }} />
                </Show>
                <FieldRow label={t("Appels maximum par partie")}>
                  {() => (
                    <div class="flex w-72 items-center gap-3 text-xs text-muted tabular-nums">
                      2
                      <input
                        type="range" min="2" max="12" step="1" value={props.ai.maxCallsPerGame} class="scio-range min-w-0 flex-1" aria-label={t("Appels maximum par partie")}
                        onInput={(event) => { setCalls(Number(event.currentTarget.value)); }}
                        onChange={(event) => { setCalls(null); props.onChangeAi({ ...props.ai, maxCallsPerGame: Number(event.currentTarget.value) }); }}
                      />
                      12
                      <b class="w-6 text-right text-sm font-semibold text-base-content">{calls() ?? props.ai.maxCallsPerGame}</b>
                    </div>
                  )}
                </FieldRow>
              </>
            )}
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
    <div class="space-y-8">
      <Section title={t("Général")}>
        {() => (
          <>
            <FieldRow label={t("Langue")}>
              {() => (
                <select
                  class={`${FIELD} w-52`}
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
            <ToggleRow
              label={t("Masquer cette fenêtre en jeu")}
              sub={() => t("Scio et l'overlay restent actifs. Rouvre-la depuis l'icône près de l'horloge.")}
              checked={props.config.autoHideMainOnGameStart}
              onChange={(autoHideMainOnGameStart) => { props.onSave({ ...props.config, autoHideMainOnGameStart }); }}
            />
          </>
        )}
      </Section>
      <MetaCard config={props.config} patchStatus={props.patchStatus} syncingPatch={props.syncingPatch} onSave={props.onSave} onSyncPatch={props.onSyncPatch} />
      <Section title={t("Mises à jour")}>
        {() => (
          <>
            <FieldRow label={`${t("Version")} ${props.updater.currentVersion()}`} sub={() => props.updater.message()}>
              {() => (
                <button type="button" class={BUTTON} disabled={props.updater.busy() || !props.updater.allowed()} onClick={() => void props.updater.check()}>
                  {props.updater.busy() ? t("Recherche…") : t("Rechercher")}
                </button>
              )}
            </FieldRow>
            <ToggleRow label={t("Rechercher au démarrage")} checked={props.config.autoCheckUpdates} onChange={(autoCheckUpdates) => { props.onSave({ ...props.config, autoCheckUpdates }); }} />
          </>
        )}
      </Section>
      <AiCard ai={props.config.ai} secretStatus={props.secretStatus} onChangeAi={(ai) => { props.onSave({ ...props.config, ai }); }} onSaveApiKey={props.onSaveApiKey} onClearApiKey={props.onClearApiKey} />
      <AdvancedCard config={props.config} onSave={props.onSave} />
    </div>
  );
}
