import { createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { formatRoleLabel, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import type { PoolSuggestion, StatGroup } from "../shared/memory-types";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { HistorySync } from "./PoolHistorySync";

const ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];

interface ChampionPoolCardProps {
  readonly pool: ChampionPoolConfig;
  readonly championNames: readonly string[];
  readonly stats: StatGroup;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
}

function PoolHeaderTabs(props: {
  readonly role: PoolRoleKey;
  readonly pool: ChampionPoolConfig;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="scio-label">{t("Ton champion pool")}</h2>
      <div class="flex gap-1">
        <For each={ROLES}>
          {(entry) => (
            <button
              type="button"
              class="flex h-7 items-center gap-1.5 rounded-full px-3 text-xs font-semibold transition-colors"
              classList={{
                "bg-base-300 text-base-content ring-1 ring-frame ring-inset": props.role === entry,
                "text-base-content/70 hover:text-base-content": props.role !== entry,
              }}
              onClick={() => {
                props.onSelectRole(entry);
              }}
            >
              <img src={roleIconUrl(entry)} alt="" class="h-4 w-4" draggable={false} />
              {formatRoleLabel(entry)}
              <span class="text-[10px] text-muted tabular-nums">{props.pool[entry].length}</span>
            </button>
          )}
        </For>
      </div>
    </div>
  );
}

function PoolChips(props: {
  readonly role: PoolRoleKey;
  readonly champions: readonly string[];
  readonly stats: StatGroup;
  readonly onRemove: (name: string) => void;
}): JSX.Element {
  return (
    <Show
      when={props.champions.length > 0}
      fallback={
        <p class="text-xs text-base-content/60">
          Aucun champion configuré pour {formatRoleLabel(props.role)}. Ils seront mis en avant
          dans l&apos;onglet Counters de Champ Select.
        </p>
      }
    >
      <div class="flex flex-wrap gap-2">
        <For each={props.champions}>
          {(champ) => (
            <span class="group flex items-center gap-2 rounded-full bg-base-100 py-1 pr-2.5 pl-1 text-sm ring-1 ring-line">
              <GameIcon src={championIconUrl(champ)} label={champ} size={26} round />
              {champ}
              <Show when={findWinRate(props.stats.champions, champ)}>
                {(rate) => (
                  <span class="text-xs text-muted tabular-nums">
                    {formatWinRatio(rate().wins, rate().games)} · {rate().games}
                  </span>
                )}
              </Show>
              <button
                type="button"
                class="text-base-content/40 hover:text-error"
                aria-label={`Retirer ${champ}`}
                onClick={() => {
                  props.onRemove(champ);
                }}
              >
                ×
              </button>
            </span>
          )}
        </For>
      </div>
    </Show>
  );
}

function PoolInputRow(props: {
  readonly role: PoolRoleKey;
  readonly draft: string;
  readonly suggestions: readonly string[];
  readonly onDraftChange: (value: string) => void;
  readonly onAdd: (name: string) => void;
}): JSX.Element {
  return (
    <>
      <div class="flex gap-2">
        <input
          type="text"
          class="input input-bordered input-sm flex-1"
          placeholder={`Ajouter un champion ${formatRoleLabel(props.role)} (ex. Ahri, Orianna)…`}
          value={props.draft}
          onInput={(event) => {
            props.onDraftChange(event.currentTarget.value);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              props.onAdd(props.suggestions[0] ?? props.draft);
            }
          }}
        />
        <button
          type="button"
          class="btn btn-sm btn-neutral border-frame text-base-content"
          onClick={() => {
            props.onAdd(props.draft);
          }}
        >
          Ajouter
        </button>
      </div>
      <Show when={props.suggestions.length > 0}>
        <div class="flex flex-wrap gap-1.5">
          <For each={props.suggestions}>
            {(name) => (
              <button
                type="button"
                class="flex items-center gap-1.5 rounded-full py-0.5 pr-2.5 pl-0.5 text-xs ring-1 ring-line hover:ring-frame"
                onClick={() => {
                  props.onAdd(name);
                }}
              >
                <GameIcon src={championIconUrl(name)} label={name} size={20} round />
                {name}
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}

export function ChampionPoolCard(props: ChampionPoolCardProps): JSX.Element {
  const [role, setRole] = createSignal<PoolRoleKey>("mid");
  const [draft, setDraft] = createSignal("");

  const currentList = (): readonly string[] => props.pool[role()];

  const suggestions = (): readonly string[] => {
    const query = draft().trim().toLowerCase();
    if (query.length === 0) {
      return [];
    }
    const existing = new Set(currentList().map((name) => name.toLowerCase()));
    return props.championNames
      .filter((name) => !existing.has(name.toLowerCase()) && name.toLowerCase().includes(query))
      .slice(0, 6);
  };

  const addChampion = (rawName: string): void => {
    const name = rawName.trim();
    if (name.length === 0) {
      return;
    }
    const list = currentList();
    if (!list.some((item) => item.toLowerCase() === name.toLowerCase())) {
      props.onChange({ ...props.pool, [role()]: [...list, name] });
    }
    setDraft("");
  };

  return (
    <div class="scio-panel">
      <div class="flex flex-col gap-3 p-4">
        <PoolHeaderTabs
          role={role()}
          pool={props.pool}
          onSelectRole={(next) => {
            setRole(next);
          }}
        />
        <PoolInputRow
          role={role()}
          draft={draft()}
          suggestions={suggestions()}
          onDraftChange={(value) => {
            setDraft(value);
          }}
          onAdd={addChampion}
        />
        <PoolChips
          role={role()}
          champions={currentList()}
          stats={props.stats}
          onRemove={(name) => {
            props.onChange({
              ...props.pool,
              [role()]: currentList().filter((item) => item !== name),
            });
          }}
        />
        <HistorySync pool={props.pool} onImportHistory={props.onImportHistory} onChange={props.onChange} />
      </div>
    </div>
  );
}
