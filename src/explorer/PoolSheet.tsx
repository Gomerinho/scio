import { For, type JSX } from "solid-js";

import { HistorySync } from "../settings/PoolHistorySync";
import { t } from "../shared/i18n";
import type { PoolSuggestion, StatGroup } from "../shared/memory-types";
import type { ChampionPoolConfig, PoolRoleKey } from "../shared/types";
import { POOL_ROLES } from "./champions-model";
import { RoleRow } from "./PoolRoleRow";
import { Sheet } from "./Sheets";

export function PoolSheet(props: {
  readonly pool: ChampionPoolConfig;
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onImportHistory: () => Promise<readonly PoolSuggestion[]>;
  readonly onChange: (next: ChampionPoolConfig) => void;
  readonly onClose: () => void;
}): JSX.Element {
  const add = (role: PoolRoleKey, name: string): void => {
    if (!props.pool[role].some((item) => item.toLowerCase() === name.toLowerCase())) {
      props.onChange({ ...props.pool, [role]: [...props.pool[role], name] });
    }
  };
  const remove = (role: PoolRoleKey, name: string): void => {
    props.onChange({ ...props.pool, [role]: props.pool[role].filter((item) => item !== name) });
  };
  return (
    <Sheet title={t("Ton champion pool")} subtitle={t("Mis en avant dans la recherche Champions et dans le Draft de Champ Select.")} onClose={props.onClose}>
      {() => (<>
      <For each={POOL_ROLES}>
        {(role) => (
          <RoleRow
            role={role}
            champions={props.pool[role]}
            names={props.names}
            stats={props.stats}
            onAdd={(name) => { add(role, name); }}
            onRemove={(name) => { remove(role, name); }}
          />
        )}
      </For>
      <HistorySync pool={props.pool} onImportHistory={props.onImportHistory} onChange={props.onChange} />
      </>)}
    </Sheet>
  );
}
