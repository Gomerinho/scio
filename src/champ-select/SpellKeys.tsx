import { For, Show, type JSX } from "solid-js";

import { BuildStep } from "../shared/BuildParts";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type { FlashKey } from "../shared/types";

const FLASH_ID = 4;

export function SpellKeys(props: { readonly spells: readonly [number, number]; readonly flashKey: FlashKey; readonly onSetFlashKey: (key: FlashKey) => void }): JSX.Element {
  const otherKey = (): FlashKey => (props.flashKey === "d" ? "f" : "d");
  const swapLabel = (): string => `${t("Saut éclair sur")} ${otherKey().toUpperCase()}`;
  return (
    <BuildStep label={t("Sorts")}>
      {() => (
        <div class="flex items-center gap-2">
          <For each={props.spells}>
            {(id, idx) => (
              <span class="flex items-center gap-1">
                <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={36} radius={4} title={summonerSpellName(id)} />
                <b class="w-3 text-xs font-semibold text-muted">{idx() === 0 ? "D" : "F"}</b>
              </span>
            )}
          </For>
          <Show when={props.spells.includes(FLASH_ID)}>
            <button type="button" class="grid size-8 place-items-center rounded-sm bg-panel text-muted hover:bg-base-300 hover:text-base-content" aria-label={swapLabel()} title={swapLabel()} onClick={() => { props.onSetFlashKey(otherKey()); }}>
              <Icon name="swap" size={16} />
            </button>
          </Show>
        </div>
      )}
    </BuildStep>
  );
}
