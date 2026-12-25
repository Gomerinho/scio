import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { ChampionCombo, ComboHeading, ComboRow } from "./ChampionCombo";
import { POOL_ROLES, poolRoleOf, poolSize, type ChampionsMode, type ChampionsState } from "./champions-model";

const RECENT_LIMIT = 4;

const modeSegments = (): readonly Segment<ChampionsMode>[] => [
  { id: "rift", label: t("Faille") }, { id: "aram", label: t("ARAM") }, { id: "mayhem", label: t("ARAM du Chaos") },
];

const roleSegments = (): readonly Segment<PoolRoleKey>[] =>
  POOL_ROLES.map((role) => ({ id: role, label: formatRoleLabel(role), iconUrl: roleIconUrl(role) }));

function SearchIdle(props: {
  readonly recent: readonly string[];
  readonly pool: ChampionPoolConfig;
  readonly pick: (name: string) => void;
}): JSX.Element {
  return (
    <>
      <Show when={props.recent.length > 0}>
        <ComboHeading label={t("Récents")} />
        <For each={props.recent.slice(0, RECENT_LIMIT)}>
          {(name) => <ComboRow name={name} hint={() => formatPoolRole(props.pool, name)} onPick={props.pick} />}
        </For>
      </Show>
      <Show when={poolSize(props.pool) > 0}>
        <ComboHeading label={t("Mon pool")} />
        <div class="flex flex-wrap gap-1 px-1">
          <For each={POOL_ROLES.flatMap((role) => props.pool[role].map((name) => [role, name] as const))}>
            {([role, name]) => (
              <button type="button" class="rounded-sm p-1 hover:bg-base-300" title={`${name}, ${formatRoleLabel(role)}`} onClick={() => { props.pick(name); }}>
                <GameIcon src={championIconUrl(name)} label={name} size={32} round />
              </button>
            )}
          </For>
        </div>
      </Show>
    </>
  );
}

function formatPoolRole(pool: ChampionPoolConfig, name: string): string {
  const role = poolRoleOf(pool, name);
  return role === null ? "" : formatRoleLabel(role);
}

function Bar(props: {
  readonly state: ChampionsState;
  readonly pool: ChampionPoolConfig;
  readonly onOpenPool: () => void;
  readonly search: () => JSX.Element;
  readonly roles: () => JSX.Element;
}): JSX.Element {
  return (
    <div class="@container space-y-2">
      <div class="flex items-center gap-2">
        {props.search()}
        <button type="button" class="ml-auto flex h-9 shrink-0 items-center gap-2 rounded-sm bg-panel px-3 font-semibold hover:bg-base-300" onClick={() => { props.onOpenPool(); }}>
          <Icon name="pool" size={16} class="text-muted" />
          {t("Mon pool")}
          <span class="text-muted tabular-nums">{poolSize(props.pool)}</span>
        </button>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <SegmentedControl ariaLabel={t("Mode")} value={props.state.mode()} segments={modeSegments()} onChange={props.state.selectMode} />
        <Show when={props.state.mode() === "rift"}>{props.roles()}</Show>
      </div>
    </div>
  );
}

export function ListBar(props: {
  readonly state: ChampionsState;
  readonly pool: ChampionPoolConfig;
  readonly onOpenPool: () => void;
  readonly onSubmit: () => void;
}): JSX.Element {
  return (
    <Bar
      state={props.state} pool={props.pool} onOpenPool={props.onOpenPool}
      search={() => (
        <label class="flex h-9 max-w-[480px] min-w-0 flex-1 items-center gap-2 rounded-sm bg-panel px-3 focus-within:bg-base-300">
          <Icon name="search" size={16} class="text-muted" />
          <input
            type="text" value={props.state.query()} placeholder={t("Chercher un champion")} aria-label={t("Chercher un champion")}
            autocomplete="off" spellcheck={false} class="min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted"
            onInput={(event) => { props.state.setQuery(event.currentTarget.value); }}
            onKeyDown={(event) => {
              if (event.key === "Enter") { props.onSubmit(); }
              if (event.key === "Escape") { props.state.setQuery(""); }
            }}
          />
        </label>
      )}
      roles={() => (
        <SegmentedControl
          ariaLabel={t("Rôle")} iconOnlyIdle value={props.state.roleFilter() ?? "all"}
          segments={[{ id: "all" as const, label: t("Tous") }, ...roleSegments()]}
          onChange={(role) => { props.state.setRoleFilter(role === "all" ? null : role); }}
        />
      )}
    />
  );
}

export function SheetBar(props: {
  readonly state: ChampionsState;
  readonly pool: ChampionPoolConfig;
  readonly names: readonly string[];
  readonly recent: readonly string[];
  readonly onOpenPool: () => void;
  readonly onPick: (name: string) => void;
}): JSX.Element {
  return (
    <Bar
      state={props.state} pool={props.pool} onOpenPool={props.onOpenPool}
      search={() => (
        <>
          <button type="button" class="flex h-9 shrink-0 items-center gap-1 rounded-sm bg-panel pr-3 pl-2 font-semibold hover:bg-base-300" title={t("Retour aux champions")} onClick={() => { props.state.showList(); }}>
            <Icon name="chevronRight" size={16} class="rotate-180 text-muted" />
            {t("Champions")}
          </button>
          <ChampionCombo
            wide names={props.names} placeholder={t("Changer de champion")} ariaLabel={t("Changer de champion")} align="left"
            hint={(name) => formatPoolRole(props.pool, name)}
            idle={(pick) => <SearchIdle recent={props.recent} pool={props.pool} pick={pick} />}
            onPick={props.onPick}
          />
        </>
      )}
      roles={() => (
        <div class="[&_button>span]:sr-only @min-[580px]:[&_button>span]:not-sr-only">
          <SegmentedControl ariaLabel={t("Rôle")} value={props.state.role()} iconOnlyIdle segments={roleSegments()} onChange={props.state.selectRole} />
        </div>
      )}
    />
  );
}
