import { For, type JSX } from "solid-js";

import { poolChampions, poolRoleOf } from "../explorer/champions-model";
import { formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import type { ChampionPoolConfig } from "../shared/types";

export const MAX_POOL_TILES = 8;

export function PoolGrid(props: { readonly pool: ChampionPoolConfig; readonly onOpenChampion: (champion: string) => void }): JSX.Element {
  const roleLabel = (champion: string): string => {
    const role = poolRoleOf(props.pool, champion);
    return role === null ? "" : formatRoleLabel(role);
  };
  return (
    <ul class="mt-4 grid grid-cols-2 gap-x-6">
      <For each={poolChampions(props.pool).slice(0, MAX_POOL_TILES)}>
        {(champion) => (
          <li>
            <button
              type="button" class="-mx-2 flex w-[calc(100%+16px)] items-center gap-3 rounded-sm px-2 py-1 text-left hover:bg-panel"
              onClick={() => { props.onOpenChampion(champion); }}
            >
              <GameIcon src={championIconUrl(champion)} label={champion} size={44} round />
              <span class="min-w-0 flex-1">
                <span class="block truncate font-semibold">{champion}</span>
                <span class="block text-xs text-muted">{roleLabel(champion)}</span>
              </span>
              <Icon name="chevronRight" size={16} class="text-muted" />
            </button>
          </li>
        )}
      </For>
    </ul>
  );
}
