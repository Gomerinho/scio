import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { Skeleton } from "../shared/Skeleton";
import { TierBadge } from "../shared/TierBadge";
import type { ChampionPoolConfig, IndexedChampion, PoolRoleKey } from "../shared/types";
import { ListBar } from "./ChampionsBar";
import { listChampions, POOL_ROLES, poolRoleOf, poolSize, searchNames, type ChampionsState, type ListedChampion } from "./champions-model";

function Faces(props: { readonly names: readonly string[]; readonly onPick: (name: string) => void }): JSX.Element {
  return (
    <For each={props.names}>
      {(name) => (
        <button type="button" class="rounded-full hover:brightness-125" title={name} onClick={() => { props.onPick(name); }}>
          <GameIcon src={championIconUrl(name)} label={name} size={40} round />
        </button>
      )}
    </For>
  );
}

function PoolShelf(props: {
  readonly pool: ChampionPoolConfig;
  readonly onPick: (name: string, role: PoolRoleKey) => void;
  readonly onOpenPool: () => void;
}): JSX.Element {
  return (
    <Show
      when={poolSize(props.pool) > 0}
      fallback={
        <div class="flex flex-wrap items-center gap-x-6 gap-y-3">
          <p class="min-w-0 flex-1 basis-80">{t("Ajoute les champions que tu joues : en Draft, Scio les classe et propose les bans qui les protègent.")}</p>
          <button type="button" class="btn bg-signal text-signal-ink" onClick={() => { props.onOpenPool(); }}>{t("Configurer mon pool")}</button>
        </div>
      }
    >
      <div>
        <h2 class="font-semibold">{t("Mon pool")}</h2>
        <div class="mt-3 flex flex-wrap gap-x-6 gap-y-3">
          <For each={POOL_ROLES.filter((role) => props.pool[role].length > 0)}>
            {(role) => (
              <div class="flex flex-wrap items-center gap-2">
                <img src={roleIconUrl(role)} alt={formatRoleLabel(role)} title={formatRoleLabel(role)} class="size-4" />
                <Faces names={props.pool[role]} onPick={(name) => { props.onPick(name, role); }} />
              </div>
            )}
          </For>
        </div>
      </div>
    </Show>
  );
}

function Tile(props: { readonly entry: ListedChampion; readonly onPick: () => void }): JSX.Element {
  return (
    <button type="button" class="flex w-full min-w-0 flex-col items-center gap-2 rounded-sm px-1 py-2 hover:bg-panel" title={props.entry.name} onClick={() => { props.onPick(); }}>
      <span class="relative">
        <GameIcon src={championIconUrl(props.entry.name)} label={props.entry.name} size={56} round />
        <Show when={props.entry.standing?.tier}>{(tier) => <span class="absolute -right-1 -bottom-1"><TierBadge tier={tier()} size={20} /></span>}</Show>
      </span>
      <span class="w-full truncate text-center text-xs">{props.entry.name}</span>
    </button>
  );
}

function NoResult(props: { readonly state: ChampionsState }): JSX.Element {
  const filtered = (): PoolRoleKey | null => (props.state.mode() === "rift" ? props.state.roleFilter() : null);
  return (
    <div>
      <p class="text-muted">
        {t("Aucun champion")} <Show when={props.state.query().trim()}>{(query) => <>« {query()} »</>}</Show>
        <Show when={filtered()}>{(role) => <> {t("au rôle")} {formatRoleLabel(role())}</>}</Show>
      </p>
      <button
        type="button" class="btn mt-4 bg-base-300 hover:brightness-125"
        onClick={() => { if (filtered() === null) { props.state.setQuery(""); } else { props.state.setRoleFilter(null); } }}
      >
        {filtered() === null ? t("Effacer la recherche") : t("Chercher dans tous les rôles")}
      </button>
    </div>
  );
}

export function ChampionList(props: {
  readonly state: ChampionsState;
  readonly names: readonly string[];
  readonly index: readonly IndexedChampion[] | undefined;
  readonly pool: ChampionPoolConfig;
  readonly recent: readonly string[];
  readonly onPick: (name: string, role: PoolRoleKey | null) => void;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const role = (): PoolRoleKey | "aram" | null => (props.state.mode() === "rift" ? props.state.roleFilter() : "aram");
  const shown = (): readonly ListedChampion[] => {
    const listed = listChampions(props.names, props.index ?? [], role());
    const byName = new Map(listed.map((entry) => [entry.name, entry]));
    return searchNames(listed.map((entry) => entry.name), props.state.query()).flatMap((name) => byName.get(name) ?? []);
  };
  const pick = (name: string): void => { props.onPick(name, props.state.mode() === "rift" ? props.state.roleFilter() : null); };
  const recent = (): readonly string[] => props.recent.filter((name) => poolRoleOf(props.pool, name) === null);
  const title = (): string => {
    const current = role();
    if (current === null) { return t("Tous les champions"); }
    const mayhem = props.state.mode() === "mayhem";
    const aram = mayhem ? t("ARAM du Chaos") : t("ARAM");
    const label = current === "aram" ? aram : formatRoleLabel(current);
    const order = mayhem ? t("d'après le classement de l'ARAM") : t("du mieux classé au moins bien classé");
    return shown().some((entry) => (entry.standing?.rank ?? null) !== null) ? `${label}, ${order}` : label;
  };
  return (
    <div class="space-y-6">
      <ListBar
        state={props.state} pool={props.pool} onOpenPool={props.onOpenPool}
        onSubmit={() => { const first = shown()[0]; if (first !== undefined && props.state.query().trim() !== "") { pick(first.name); } }}
      />
      <Show when={props.state.query().trim() === ""}>
        <div class="flex flex-wrap gap-x-12 gap-y-6 rounded-sm bg-panel p-4">
          <PoolShelf pool={props.pool} onPick={props.onPick} onOpenPool={props.onOpenPool} />
          <Show when={recent().length > 0}>
            <div>
              <h2 class="font-semibold">{t("Joués récemment")}</h2>
              <div class="mt-3 flex flex-wrap gap-2"><Faces names={recent()} onPick={(name) => { props.onPick(name, null); }} /></div>
            </div>
          </Show>
        </div>
      </Show>
      <Show when={props.names.length > 0 && (role() === null || props.index !== undefined)} fallback={<Skeleton />}>
        <section>
          <h2 class="text-lg font-semibold">{title()}</h2>
          <Show when={shown().length > 0} fallback={<div class="mt-4"><NoResult state={props.state} /></div>}>
            <ul class="-mx-1 mt-3 grid grid-cols-[repeat(auto-fill,minmax(84px,1fr))] gap-1">
              <For each={shown()}>{(entry) => <li><Tile entry={entry} onPick={() => { pick(entry.name); }} /></li>}</For>
            </ul>
          </Show>
        </section>
      </Show>
    </div>
  );
}
