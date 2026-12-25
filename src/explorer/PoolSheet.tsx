import { createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { errorMessage } from "../shared/store-effects";
import type { ChampionPoolConfig, PoolRoleKey, PoolSuggestion, StatGroup } from "../shared/types";
import { poolSize } from "./champions-model";
import { PoolRoleCard } from "./PoolRoleCard";

const PRIMARY = "bg-signal text-signal-ink";
const SECONDARY = "bg-base-300 hover:brightness-125";

const inPool = (pool: ChampionPoolConfig, role: PoolRoleKey, name: string): boolean =>
  pool[role].some((item) => item.toLowerCase() === name.toLowerCase());

export function PoolSheetBody(props: {
  readonly roles: readonly PoolRoleKey[];
  readonly pool: ChampionPoolConfig;
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
}): JSX.Element {
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [imported, setImported] = createSignal<readonly PoolSuggestion[] | null>(null);
  const pending = (): readonly PoolSuggestion[] => (imported() ?? []).filter((entry) => !inPool(props.pool, entry.role, entry.champion));
  const add = (entries: readonly { readonly role: PoolRoleKey; readonly champion: string }[]): void => {
    const next = { ...props.pool };
    for (const { role, champion } of entries) {
      if (!inPool(next, role, champion)) { next[role] = [...next[role], champion]; }
    }
    props.onChange(next);
  };
  const remove = (role: PoolRoleKey, name: string): void => {
    props.onChange({ ...props.pool, [role]: props.pool[role].filter((item) => item !== name) });
  };
  const sync = async (): Promise<void> => {
    setLoading(true);
    setError(null);
    try { setImported(await props.onImportHistory()); } catch (err: unknown) { setError(errorMessage(err)); } finally { setLoading(false); }
  };
  return (
    <>
      <p class="text-muted">{t("En Draft, Scio classe ces champions et propose les bans qui les protègent.")}</p>
      <div class="mt-4 flex flex-wrap gap-2">
        <Show when={pending().length > 0}>
          <button type="button" class={`btn ${PRIMARY}`} onClick={() => { add(pending()); }}>{t("Tout ajouter")} ({pending().length})</button>
        </Show>
        <button type="button" class={`btn ${poolSize(props.pool) === 0 && pending().length === 0 ? PRIMARY : SECONDARY}`} disabled={loading()} onClick={() => { void sync(); }}>
          {loading() ? t("Synchronisation…") : t("Importer depuis l'historique")}
        </button>
      </div>
      <Show when={error()}>{(message) => <p class="mt-3 text-error" role="alert">{message()}</p>}</Show>
      <Show when={imported() !== null && pending().length === 0}>
        <p class="mt-3 text-muted">{t("Rien à ajouter : aucun autre champion joué au moins 2 fois récemment.")}</p>
      </Show>
      <div class="mt-6 space-y-2">
        <For each={props.roles}>
          {(role) => (
            <PoolRoleCard
              role={role} champions={props.pool[role]} suggestions={pending().filter((entry) => entry.role === role)} names={props.names} stats={props.stats}
              onAdd={(champion) => { add([{ role, champion }]); }} onRemove={(name) => { remove(role, name); }}
            />
          )}
        </For>
      </div>
    </>
  );
}
