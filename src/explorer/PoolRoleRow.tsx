import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatRoleLabel, formatWinRatio } from "../shared/format";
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

function RoleRow(props: {
  readonly role: PoolRoleKey;
  readonly champions: readonly string[];
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onAdd: (name: string) => void;
  readonly onRemove: (name: string) => void;
}): JSX.Element {
  const [adding, setAdding] = createSignal(false);
  return (
    <div class="grid grid-cols-[112px_minmax(0,1fr)] items-start gap-4 pb-6">
      <span class="flex h-10 items-center gap-2 font-semibold">
        <img src={roleIconUrl(props.role)} alt="" class="size-4 opacity-80" />
        {formatRoleLabel(props.role)}
      </span>
      <div class="flex flex-wrap items-center gap-2">
        <For each={props.champions}>
          {(name) => (
            <span class="flex h-10 items-center gap-2 rounded-sm bg-base-300 pr-1 pl-2 font-semibold">
              <GameIcon src={championIconUrl(name)} label={name} size={24} round />
              {name}
              <Show when={findWinRate(props.stats.champions, name)}>
                {(rate) => <span class="text-xs font-normal text-muted">{formatWinRatio(rate().wins, rate().games)} WR {t("sur")} {rate().games}</span>}
              </Show>
              <button type="button" class="grid size-8 place-items-center rounded-sm text-muted hover:text-error" aria-label={`${t("Retirer")} ${name}`} title={`${t("Retirer")} ${name}`} onClick={() => { props.onRemove(name); }}>
                <Icon name="close" size={14} />
              </button>
            </span>
          )}
        </For>
        <Show
          when={adding()}
          fallback={
            <button type="button" class="flex h-10 items-center gap-2 rounded-sm px-2 font-semibold text-muted hover:bg-base-300 hover:text-base-content" onClick={() => { setAdding(true); }}>
              <Icon name="plus" size={14} />
              {props.champions.length === 0 ? `${t("Ajouter un champion")} ${formatRoleLabel(props.role)}` : t("Ajouter")}
            </button>
          }
        >
          <ChampionCombo
            names={props.names.filter((name) => !props.champions.includes(name))}
            placeholder={t("Nom du champion")} ariaLabel={`${t("Ajouter un champion")} ${formatRoleLabel(props.role)}`}
            align="left" autoFocus hint={() => ""}
            idle={() => <p class="px-2 py-2 text-muted">{t("Tape le début d'un nom.")}</p>}
            onPick={props.onAdd} onDismiss={() => { setAdding(false); }}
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
    try { setImported(await props.onImportHistory()); } catch (err: unknown) { setError(errorMessage(err)); } finally { setLoading(false); }
  };
  const add = (entries: readonly PoolSuggestion[]): void => {
    const next = { ...props.pool };
    for (const entry of entries) {
      if (!inPool(next, entry.role, entry.champion)) { next[entry.role] = [...next[entry.role], entry.champion]; }
    }
    props.onChange(next);
  };
  return (
    <div class="space-y-4 pt-6">
      <div>
        <button type="button" class="btn bg-base-300 hover:brightness-125" disabled={loading()} onClick={() => { void sync(); }}>
          {loading() ? t("Synchronisation…") : t("Importer depuis l'historique")}
        </button>
        <p class="mt-2 text-muted">{t("Ajoute les champions joués au moins 2 fois dans tes dernières parties, au rôle où tu les as joués. Rien n'est retiré.")}</p>
      </div>
      <Show when={error()}>{(message) => <p class="text-error" role="alert">{message()}</p>}</Show>
      <Show when={imported() !== null && pending().length === 0}>
        <p class="text-muted">{t("Rien à ajouter : ton pool couvre déjà tes champions récents (2 parties minimum).")}</p>
      </Show>
      <Show when={pending().length > 0}>
        <div class="space-y-3">
          <ul class="space-y-1">
            <For each={pending()}>
              {(entry) => (
                <li class="flex items-center gap-3">
                  <GameIcon src={championIconUrl(entry.champion)} label={entry.champion} size={32} round />
                  <span class="min-w-0 flex-1 truncate">{entry.champion} <span class="text-muted">{formatRoleLabel(entry.role)}</span></span>
                  <span class="text-muted">{formatWinRatio(entry.wins, entry.games)} WR {t("sur")} {formatGamesCount(entry.games)}</span>
                  <button type="button" class="grid size-8 place-items-center rounded-sm text-muted hover:bg-base-300 hover:text-base-content" aria-label={`${t("Ajouter")} ${entry.champion} (${formatRoleLabel(entry.role)})`} title={`${t("Ajouter")} ${entry.champion}`} onClick={() => { add([entry]); }}>
                    <Icon name="plus" size={14} />
                  </button>
                </li>
              )}
            </For>
          </ul>
          <button type="button" class="btn bg-base-300 hover:brightness-125" onClick={() => { add(pending()); }}>{t("Tout ajouter")}</button>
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
    if (!inPool(props.pool, role, name)) { props.onChange({ ...props.pool, [role]: [...props.pool[role], name] }); }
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
