import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { ChampionCombo, ComboHeading, ComboRow } from "./ChampionCombo";
import { POOL_ROLES, poolRoleOf, type ChampionsMode } from "./champions-model";

const RECENT_LIMIT = 4;

function poolCount(pool: ChampionPoolConfig): number {
  return POOL_ROLES.reduce((sum, role) => sum + pool[role].length, 0);
}

function poolSummary(pool: ChampionPoolConfig): string {
  const count = poolCount(pool);
  if (count === 0) {
    return t("Ton pool est vide");
  }
  const empty = POOL_ROLES.filter((role) => pool[role].length === 0).map((role) => formatRoleLabel(role));
  const champions = `${String(count)} ${t(count > 1 ? "champions" : "champion")}`;
  return empty.length === 0 || empty.length === POOL_ROLES.length ? champions : `${champions} · ${empty.join(", ")} ${t(empty.length > 1 ? "vides" : "vide")}`;
}

function PoolFaces(props: { readonly pool: ChampionPoolConfig; readonly onPick: (name: string) => void }): JSX.Element {
  return (
    <div class="flex flex-wrap gap-1.5 px-2 pt-1 pb-2">
      <For each={POOL_ROLES.flatMap((role) => props.pool[role].map((name) => [role, name] as const))}>
        {([role, name]) => (
          <button
            type="button"
            class="flex h-[30px] items-center gap-1.5 rounded-full border border-line bg-panel pr-2 pl-[3px] text-xs font-semibold hover:border-frame"
            title={formatRoleLabel(role)}
            onClick={() => { props.onPick(name); }}
          >
            <GameIcon src={championIconUrl(name)} label={name} size={22} round />
            {name}
            <img src={roleIconUrl(role)} alt="" class="size-4 opacity-70" />
          </button>
        )}
      </For>
    </div>
  );
}

function SearchIdle(props: {
  readonly recent: readonly string[];
  readonly pool: ChampionPoolConfig;
  readonly pick: (name: string) => void;
  readonly onManagePool: () => void;
}): JSX.Element {
  return (
    <>
      <Show when={props.recent.length > 0}>
        <ComboHeading label={t("Récents")} />
        <For each={props.recent.slice(0, RECENT_LIMIT)}>
          {(name) => <ComboRow name={name} hint={() => formatPoolRole(props.pool, name)} onPick={props.pick} />}
        </For>
      </Show>
      <Show when={poolCount(props.pool) > 0}>
        <ComboHeading label={t("Ton pool")} />
        <PoolFaces pool={props.pool} onPick={props.pick} />
      </Show>
      <div
        class="flex items-center gap-2 px-2 pb-1"
        classList={{ "mt-1 border-t border-line pt-2": props.recent.length > 0 || poolCount(props.pool) > 0 }}
      >
        <button type="button" class="flex h-7 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content" onClick={() => { props.onManagePool(); }}>
          <Icon name="pool" size={14} />
          {poolCount(props.pool) > 0 ? t("Gérer ton pool") : t("Configurer ton pool")}
        </button>
        <span class="ml-auto text-[11.5px] text-muted">{poolSummary(props.pool)}</span>
      </div>
    </>
  );
}

function formatPoolRole(pool: ChampionPoolConfig, name: string): string {
  const role = poolRoleOf(pool, name);
  return role === null ? "" : `${t("Ton pool")} · ${formatRoleLabel(role)}`;
}

export function ChampionsBar(props: {
  readonly champion: string | null;
  readonly names: readonly string[];
  readonly recent: readonly string[];
  readonly pool: ChampionPoolConfig;
  readonly mode: ChampionsMode;
  readonly role: PoolRoleKey;
  readonly onPickChampion: (name: string) => void;
  readonly onMode: (mode: ChampionsMode) => void;
  readonly onRole: (role: PoolRoleKey) => void;
  readonly onManagePool: () => void;
}): JSX.Element {
  return (
    <div class="flex h-[60px] shrink-0 items-center gap-3 border-b border-line pr-5 pl-6 max-[999px]:gap-2 max-[999px]:pr-3.5 max-[999px]:pl-[18px]">
      <ChampionCombo
        names={props.names}
        placeholder={props.champion ?? t("Chercher un champion")}
        ariaLabel={t("Chercher un champion")}
        align="left"
        leading={() => (
          <Show when={props.champion} fallback={<span class="w-1" />}>
            {(name) => <GameIcon src={championIconUrl(name())} label={name()} size={28} round />}
          </Show>
        )}
        hint={(name) => formatPoolRole(props.pool, name)}
        idle={(pick) => <SearchIdle recent={props.recent} pool={props.pool} pick={pick} onManagePool={props.onManagePool} />}
        onPick={props.onPickChampion}
      />
      <SegmentedControl
        dense
        ariaLabel={t("Mode")}
        value={props.mode}
        segments={[{ id: "rift", label: t("Faille"), icon: "rift" }, { id: "aram", label: t("ARAM du Chaos"), icon: "dice" }]}
        onChange={props.onMode}
      />
      <Show when={props.mode === "rift"}>
        <SegmentedControl
          dense
          ariaLabel={t("Rôle")}
          value={props.role}
          iconOnlyIdle
          segments={POOL_ROLES.map((role) => ({ id: role, label: formatRoleLabel(role), iconUrl: roleIconUrl(role) }))}
          onChange={props.onRole}
        />
      </Show>
    </div>
  );
}
