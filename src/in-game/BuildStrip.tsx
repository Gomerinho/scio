import { Index, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { ItemIcon } from "../shared/ItemIcon";
import type { InGameState } from "../shared/types";
import { eta, type PricedRow } from "./build-rows";

export function BuildStrip(props: { readonly game: InGameState; readonly rows: readonly PricedRow[]; readonly onSelectItem: (itemId: number) => void }): JSX.Element {
  return (
    <ol class="-mx-1 flex gap-1 empty:hidden" aria-label={t("Ton build")}>
      <Index each={props.rows}>
        {(row) => (
          <li class="min-w-0 flex-1 text-xs text-muted">
            <Show
              when={!row().owned}
              fallback={
                <div class="p-1">
                  <ItemIcon id={row().item.id} name={row().item.name} size={36} radius={4} class="opacity-40" />
                  <span class="mt-1 block">{t("acheté")}</span>
                </div>
              }
            >
              <button
                type="button" class="block w-full rounded-sm p-1 text-left hover:bg-panel" classList={{ "bg-panel text-base-content": row().isTarget }}
                aria-label={`${t("Viser")} ${row().item.name}`} aria-pressed={row().isTarget} onClick={() => { props.onSelectItem(row().item.id); }}
              >
                <ItemIcon focusable={false} id={row().item.id} name={row().item.name} size={36} radius={4} />
                <span class="mt-1 block min-h-4 tabular-nums">{eta(props.game, row().goldNeeded)}</span>
              </button>
            </Show>
          </li>
        )}
      </Index>
    </ol>
  );
}
