import { createSignal, For, Match, Show, Switch, type JSX } from "solid-js";

import { POOL_ROLES } from "../explorer/champions-model";
import { formatGamesCount, formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import { errorMessage } from "../shared/store-effects";
import type { ChampionPoolConfig, PoolRoleKey, PoolSuggestion } from "../shared/types";

type ImportState =
  | { readonly status: "idle" | "loading" }
  | { readonly status: "failed"; readonly message: string }
  | { readonly status: "done"; readonly found: readonly PoolSuggestion[] };

function poolFrom(found: readonly PoolSuggestion[]): ChampionPoolConfig {
  const names = (role: PoolRoleKey): readonly string[] => found.filter((entry) => entry.role === role).map((entry) => entry.champion);
  return { top: names("top"), jungle: names("jungle"), mid: names("mid"), bottom: names("bottom"), support: names("support") };
}

function Suggestions(props: { readonly found: readonly PoolSuggestion[] }): JSX.Element {
  const sorted = (): readonly PoolSuggestion[] => POOL_ROLES.flatMap((role) => props.found.filter((entry) => entry.role === role));
  return (
    <ul class="mb-3 flex flex-wrap gap-2">
      <For each={sorted()}>
        {(entry) => (
          <li title={`${entry.champion}, ${formatRoleLabel(entry.role)}, ${formatGamesCount(entry.games)}`}>
            <GameIcon src={championIconUrl(entry.champion)} label={entry.champion} title="" size={32} round />
          </li>
        )}
      </For>
    </ul>
  );
}

export function PoolStep(props: {
  readonly connected: boolean;
  readonly onImport: () => Promise<readonly PoolSuggestion[]>;
  readonly onSave: (pool: ChampionPoolConfig) => void;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const [state, setState] = createSignal<ImportState>({ status: "idle" });
  const found = (): readonly PoolSuggestion[] => {
    const current = state();
    return current.status === "done" ? current.found : [];
  };
  const failure = (): string | null => {
    const current = state();
    return current.status === "failed" ? current.message : null;
  };
  const nothingFound = (): boolean => state().status === "done" && found().length === 0;
  const importable = (): boolean => props.connected && !nothingFound();
  const run = async (): Promise<void> => {
    setState({ status: "loading" });
    try {
      setState({ status: "done", found: await props.onImport() });
    } catch (err: unknown) {
      setState({ status: "failed", message: errorMessage(err) });
    }
  };
  return (
    <>
      <Show when={failure()}>{(message) => <p class="mb-3 text-error" role="alert">{message()}</p>}</Show>
      <Show when={nothingFound()}><p class="mb-3 text-muted" role="status">{t("Aucun champion joué au moins 2 fois récemment.")}</p></Show>
      <Show when={found().length > 0}><Suggestions found={found()} /></Show>
      <div class="flex flex-wrap gap-2">
        <Switch>
          <Match when={found().length > 0}>
            <button type="button" class="scio-cta" onClick={() => { props.onSave(poolFrom(found())); }}>{t("Ajouter ces champions")}</button>
          </Match>
          <Match when={importable()}>
            <button type="button" class="scio-cta" disabled={state().status === "loading"} onClick={() => { void run(); }}>
              {state().status === "loading" ? t("Lecture de ton historique…") : t("Importer mes champions")}
            </button>
          </Match>
        </Switch>
        <button type="button" class={importable() ? "btn h-11 bg-base-300 hover:brightness-125" : "scio-cta"} onClick={() => { props.onOpenPool(); }}>
          {importable() ? t("Choisir moi-même") : t("Configurer mon pool")}
        </button>
      </div>
    </>
  );
}
