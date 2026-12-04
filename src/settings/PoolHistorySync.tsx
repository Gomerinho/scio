import { createSignal, For, Show, type JSX } from "solid-js";

import { formatRoleLabel, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import type { PoolSuggestion } from "../shared/memory-types";
import { errorMessage } from "../shared/store-effects";
import type { ChampionPoolConfig } from "../shared/types";

function isInPool(pool: ChampionPoolConfig, entry: PoolSuggestion): boolean {
  return pool[entry.role].some((name) => name.toLowerCase() === entry.champion.toLowerCase());
}

function SuggestionList(props: {
  readonly suggestions: readonly PoolSuggestion[];
  readonly onAdd: (entries: readonly PoolSuggestion[]) => void;
}): JSX.Element {
  return (
    <div class="space-y-2">
      <ul class="space-y-1 text-sm">
        <For each={props.suggestions}>
          {(entry) => (
            <li class="flex items-center gap-2">
              <GameIcon src={championIconUrl(entry.champion)} label={entry.champion} size={22} round />
              <span class="min-w-0 flex-1 truncate">
                {formatRoleLabel(entry.role)} · {entry.champion}
              </span>
              <span class="text-xs text-muted tabular-nums">
                {formatWinRatio(entry.wins, entry.games)} · {entry.games}
              </span>
              <button
                type="button"
                class="grid size-7 place-items-center rounded-lg text-muted hover:bg-base-300 hover:text-base-content"
                aria-label={`Ajouter ${entry.champion} (${formatRoleLabel(entry.role)})`}
                title={`Ajouter ${entry.champion} (${formatRoleLabel(entry.role)})`}
                onClick={() => { props.onAdd([entry]); }}
              >
                <Icon name="plus" size={14} />
              </button>
            </li>
          )}
        </For>
      </ul>
      <button type="button" class="btn btn-xs btn-neutral border-frame text-base-content" onClick={() => { props.onAdd(props.suggestions); }}>
        Tout ajouter
      </button>
    </div>
  );
}

export function HistorySync(props: {
  readonly pool: ChampionPoolConfig;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
}): JSX.Element {
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [imported, setImported] = createSignal<readonly PoolSuggestion[] | null>(null);
  const pending = (): readonly PoolSuggestion[] => (imported() ?? []).filter((entry) => !isInPool(props.pool, entry));

  const sync = async (): Promise<void> => {
    setLoading(true);
    setError(null);
    try {
      setImported(await props.onImportHistory());
    } catch (err: unknown) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  };

  const add = (entries: readonly PoolSuggestion[]): void => {
    const next = { ...props.pool };
    for (const entry of entries) {
      if (!isInPool(next, entry)) {
        next[entry.role] = [...next[entry.role], entry.champion];
      }
    }
    props.onChange(next);
  };

  return (
    <div class="space-y-2 border-t border-line pt-3">
      <div class="flex flex-wrap items-center gap-3">
        <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" disabled={loading()} onClick={() => { void sync(); }}>
          {loading() ? "Synchronisation…" : "Importer depuis l'historique"}
        </button>
        <p class="min-w-0 flex-1 text-xs text-muted">
          Ajoute les champions joués au moins 2 fois dans tes dernières parties, au rôle où tu les as joués. Rien n'est retiré.
        </p>
      </div>
      <Show when={error()}>{(message) => <p class="text-xs text-error" role="alert">{message()}</p>}</Show>
      <Show when={imported() !== null && pending().length === 0}>
        <p class="text-xs text-muted">Rien à ajouter : ton pool couvre déjà tes champions récents (2 parties minimum).</p>
      </Show>
      <Show when={pending().length > 0}>
        <SuggestionList suggestions={pending()} onAdd={add} />
      </Show>
    </div>
  );
}
