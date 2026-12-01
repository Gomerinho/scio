import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type { FlashKey } from "../shared/types";

export function SpellsBlock(props: {
  readonly spells: readonly [number, number];
  readonly currentSpells: readonly [number, number];
  readonly flashKey: FlashKey;
  readonly disabled: boolean;
  readonly onSetFlashKey: (key: FlashKey) => void;
  readonly onImport: (spells: readonly [number, number]) => void;
}): JSX.Element {
  const imported = (): boolean => props.spells[0] === props.currentSpells[0] && props.spells[1] === props.currentSpells[1];
  const hasFlash = (): boolean => props.spells.includes(4);

  return (
    <div class="space-y-1.5">
      <span class="scio-label">Sorts</span>
      <div class="flex flex-wrap items-center gap-2">
        <div class="flex gap-1.5">
          <For each={props.spells}>
            {(id) => <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={40} title={summonerSpellName(id)} class="ring-1 ring-frame" />}
          </For>
        </div>
        <div class="flex flex-col gap-1">
          <Show when={hasFlash()}>
            <div class="flex items-center gap-1 text-[10px] text-muted">
              <span>Saut éclair sur</span>
              <For each={["d", "f"] as const}>
                {(key) => (
                  <button
                    type="button"
                    class="rounded-sm px-1.5 py-0.5 font-bold ring-1 ring-line"
                    classList={{ "bg-accent/20 text-accent": props.flashKey === key }}
                    onClick={() => { props.onSetFlashKey(key); }}
                  >
                    {key.toUpperCase()}
                  </button>
                )}
              </For>
            </div>
          </Show>
          <button
            type="button"
            class="btn btn-xs"
            classList={{ "btn-success btn-outline": imported(), "btn-primary": !imported() }}
            disabled={props.disabled}
            onClick={() => { props.onImport(props.spells); }}
          >
            {imported() ? "✓ Sorts importés" : "Importer les sorts"}
          </button>
        </div>
      </div>
    </div>
  );
}
