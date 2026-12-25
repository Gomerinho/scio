import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { ChampionCombo, ComboHeading, ComboRow } from "./ChampionCombo";
import { POOL_ROLES, poolRoleOf, type ChampionsMode } from "./champions-model";

const RECENT_LIMIT = 4;

function PoolFaces(props: { readonly pool: ChampionPoolConfig; readonly onPick: (name: string) => void }): JSX.Element {
  return (
    <div class="flex flex-wrap gap-1 px-1">
      <For each={POOL_ROLES.flatMap((role) => props.pool[role].map((name) => [role, name] as const))}>
        {([role, name]) => (
          <button type="button" class="rounded-sm p-1 hover:bg-base-300" title={`${name}, ${formatRoleLabel(role)}`} onClick={() => { props.onPick(name); }}>
            <GameIcon src={championIconUrl(name)} label={name} size={32} round />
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
  const pooled = (): boolean => POOL_ROLES.some((role) => props.pool[role].length > 0);
  return (
    <>
      <Show when={props.recent.length > 0}>
        <ComboHeading label={t("Récents")} />
        <For each={props.recent.slice(0, RECENT_LIMIT)}>
          {(name) => <ComboRow name={name} hint={() => formatPoolRole(props.pool, name)} onPick={props.pick} />}
        </For>
      </Show>
      <Show when={pooled()}>
        <ComboHeading label={t("Ton pool")} />
        <PoolFaces pool={props.pool} onPick={props.pick} />
      </Show>
      <button type="button" class="mt-2 w-full rounded-sm px-2 py-2 text-left font-semibold hover:bg-base-300" onClick={() => { props.onManagePool(); }}>
        {pooled() ? t("Gérer ton pool") : t("Configurer ton pool")}
      </button>
    </>
  );
}

function formatPoolRole(pool: ChampionPoolConfig, name: string): string {
  const role = poolRoleOf(pool, name);
  return role === null ? "" : formatRoleLabel(role);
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
    <div class="flex flex-wrap items-center gap-2">
      <ChampionCombo
        names={props.names}
        placeholder={t("Champion")}
        ariaLabel={t("Chercher un champion")}
        align="left"
        hint={(name) => formatPoolRole(props.pool, name)}
        idle={(pick, close) => <SearchIdle recent={props.recent} pool={props.pool} pick={pick} onManagePool={() => { close(); props.onManagePool(); }} />}
        onPick={props.onPickChampion}
      />
      <Show when={props.champion !== null}>
        <SegmentedControl
          ariaLabel={t("Mode")}
          value={props.mode}
          segments={[{ id: "rift", label: t("Faille") }, { id: "aram", label: t("ARAM du Chaos") }]}
          onChange={props.onMode}
        />
        <Show when={props.mode === "rift"}>
          <SegmentedControl
            ariaLabel={t("Rôle")}
            value={props.role}
            iconOnlyIdle
            segments={POOL_ROLES.map((role) => ({ id: role, label: formatRoleLabel(role), iconUrl: roleIconUrl(role) }))}
            onChange={props.onRole}
          />
        </Show>
      </Show>
    </div>
  );
}
