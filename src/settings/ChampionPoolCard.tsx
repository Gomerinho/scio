import { createSignal, For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";

const ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];

interface ChampionPoolCardProps {
  readonly pool: ChampionPoolConfig;
  readonly championNames: readonly string[];
  readonly onChange: (next: ChampionPoolConfig) => void;
}

function PoolHeaderTabs(props: {
  readonly role: PoolRoleKey;
  readonly pool: ChampionPoolConfig;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-sm font-semibold uppercase tracking-wider text-base-content/70">
        Champion Pool personnel
      </h2>
      <div class="tabs tabs-box tabs-xs bg-base-100">
        <For each={ROLES}>
          {(entry) => (
            <button
              type="button"
              class="tab"
              classList={{ "tab-active": props.role === entry }}
              onClick={() => {
                props.onSelectRole(entry);
              }}
            >
              {formatRoleLabel(entry)} ({props.pool[entry].length})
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
      <div class="flex flex-wrap gap-1.5">
        <For each={props.champions}>
          {(champ) => (
            <span class="badge badge-primary gap-1.5 py-2.5 text-xs">
              {champ}
              <button
                type="button"
                class="opacity-75 hover:opacity-100"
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
          class="btn btn-sm btn-primary"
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
                class="btn btn-xs btn-outline"
                onClick={() => {
                  props.onAdd(name);
                }}
              >
                + {name}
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
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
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
          onRemove={(name) => {
            props.onChange({
              ...props.pool,
              [role()]: currentList().filter((item) => item !== name),
            });
          }}
        />
      </div>
    </div>
  );
}
