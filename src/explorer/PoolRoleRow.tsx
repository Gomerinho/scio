import { createSignal, For, Show, type JSX } from "solid-js";

import { formatRoleLabel, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import { errorMessage } from "../shared/store-effects";
import type { ChampionPoolConfig, PoolRoleKey, PoolSuggestion, StatGroup } from "../shared/types";
import { ChampionCombo } from "./ChampionCombo";

const inPool = (pool: ChampionPoolConfig, role: PoolRoleKey, name: string): boolean =>
  pool[role].some((item) => item.toLowerCase() === name.toLowerCase());

function PoolChip(props: { readonly name: string; readonly stats: StatGroup; readonly onRemove: () => void }): JSX.Element {
  return (
    <span class="flex h-9 items-center gap-2 rounded-full border border-line bg-panel pr-1 pl-1 text-[13px] font-semibold">
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={26} round />
      {props.name}
      <Show when={findWinRate(props.stats.champions, props.name)}>
        {(rate) => <span class="text-xs font-medium text-muted tabular-nums">{formatWinRatio(rate().wins, rate().games)} · {rate().games}</span>}
      </Show>
      <button
        type="button"
        class="grid size-7 place-items-center rounded-full text-muted hover:bg-base-300 hover:text-error"
        aria-label={`${t("Retirer")} ${props.name}`}
        title={`${t("Retirer")} ${props.name}`}
        onClick={() => { props.onRemove(); }}
      >
        <Icon name="close" size={14} />
      </button>
    </span>
  );
}

function RoleRow(props: {
  readonly role: PoolRoleKey;
  readonly champions: readonly string[];
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onAdd: (name: string) => void;
  readonly onRemove: (name: string) => void;
}): JSX.Element {
  const [adding, setAdding] = createSignal(false);
  const available = (): readonly string[] => props.names.filter((name) => !props.champions.includes(name));
  return (
    <div class="grid grid-cols-[110px_minmax(0,1fr)] items-start gap-3 border-t border-line py-3 first:border-t-0">
      <span class="flex h-9 items-center gap-2 text-[13px] font-semibold">
        <img src={roleIconUrl(props.role)} alt="" class="size-4 opacity-80" />
        {formatRoleLabel(props.role)}
      </span>
      <div class="flex flex-wrap items-center gap-2">
        <For each={props.champions}>{(name) => <PoolChip name={name} stats={props.stats} onRemove={() => { props.onRemove(name); }} />}</For>
        <Show
          when={adding()}
          fallback={
            <button
              type="button"
              class="flex h-9 items-center gap-1.5 rounded-full border border-dashed border-frame px-3 text-xs font-semibold text-base-content/70 hover:text-base-content"
              onClick={() => { setAdding(true); }}
            >
              <Icon name="plus" size={13} />
              {props.champions.length === 0 ? `${t("Ajouter un champion")} ${formatRoleLabel(props.role)}` : t("Ajouter")}
            </button>
          }
        >
          <ChampionCombo
            names={available()}
            placeholder={t("Nom du champion")}
            ariaLabel={`${t("Ajouter un champion")} ${formatRoleLabel(props.role)}`}
            align="left"
            autoFocus
            leading={() => <span class="w-1" />}
            hint={() => ""}
            idle={() => <p class="px-2 py-2 text-xs text-muted">{t("Tape le début d'un nom.")}</p>}
            onPick={props.onAdd}
            onDismiss={() => { setAdding(false); }}
          />
        </Show>
      </div>
    </div>
  );
}

function HistorySync(props: {
  readonly pool: ChampionPoolConfig;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
}): JSX.Element {
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [imported, setImported] = createSignal<readonly PoolSuggestion[] | null>(null);
  const pending = (): readonly PoolSuggestion[] => (imported() ?? []).filter((entry) => !inPool(props.pool, entry.role, entry.champion));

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
      if (!inPool(next, entry.role, entry.champion)) {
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
        <div class="space-y-2">
          <ul class="space-y-1 text-sm">
            <For each={pending()}>
              {(entry) => (
                <li class="flex items-center gap-2">
                  <GameIcon src={championIconUrl(entry.champion)} label={entry.champion} size={22} round />
                  <span class="min-w-0 flex-1 truncate">{formatRoleLabel(entry.role)} · {entry.champion}</span>
                  <span class="text-xs text-muted tabular-nums">{formatWinRatio(entry.wins, entry.games)} · {entry.games}</span>
                  <button
                    type="button"
                    class="grid size-7 place-items-center rounded-lg text-muted hover:bg-base-300 hover:text-base-content"
                    aria-label={`Ajouter ${entry.champion} (${formatRoleLabel(entry.role)})`}
                    title={`Ajouter ${entry.champion} (${formatRoleLabel(entry.role)})`}
                    onClick={() => { add([entry]); }}
                  >
                    <Icon name="plus" size={14} />
                  </button>
                </li>
              )}
            </For>
          </ul>
          <button type="button" class="btn btn-xs btn-neutral border-frame text-base-content" onClick={() => { add(pending()); }}>
            Tout ajouter
          </button>
        </div>
      </Show>
    </div>
  );
}

export function PoolSheetBody(props: {
  readonly roles: readonly PoolRoleKey[];
  readonly pool: ChampionPoolConfig;
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
}): JSX.Element {
  const add = (role: PoolRoleKey, name: string): void => {
    if (!inPool(props.pool, role, name)) {
      props.onChange({ ...props.pool, [role]: [...props.pool[role], name] });
    }
  };
  const remove = (role: PoolRoleKey, name: string): void => {
    props.onChange({ ...props.pool, [role]: props.pool[role].filter((item) => item !== name) });
  };
  return (
    <>
      <For each={props.roles}>
        {(role) => <RoleRow role={role} champions={props.pool[role]} names={props.names} stats={props.stats} onAdd={(name) => { add(role, name); }} onRemove={(name) => { remove(role, name); }} />}
      </For>
      <HistorySync pool={props.pool} onImportHistory={props.onImportHistory} onChange={props.onChange} />
    </>
  );
}
