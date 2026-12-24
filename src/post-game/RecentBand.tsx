import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { MatchRecord } from "../shared/memory-types";
import { tipOn } from "../shared/tip";
import { Triangle } from "../shared/Triangle";
import { MatchTip } from "./MatchList";

export function RecentBand(props: { readonly memory: Memory; readonly listing: boolean; readonly onList: (open: boolean) => void }): JSX.Element {
  const isShown = (match: MatchRecord): boolean => !props.listing && props.memory.selected()?.record.id === match.id;
  return (
    <div class="flex items-start gap-4">
      <ul class="-m-1 flex min-w-0 flex-1 gap-2 overflow-x-auto p-1">
        <For each={props.memory.matches()}>
          {(match) => {
            const tip = tipOn(() => <MatchTip match={match} />);
            return (
              <li>
                <button
                  type="button" aria-pressed={isShown(match)} aria-label={match.champion}
                  class="block rounded-sm text-center text-xs" classList={{ "text-muted hover:text-base-content": !isShown(match), "font-semibold": isShown(match) }}
                  onClick={() => { props.onList(false); void props.memory.select(match.id); }} {...tip}
                >
                  <GameIcon
                    src={championIconUrl(match.champion)} label={match.champion} title="" size={48} radius={4}
                    class={isShown(match) ? "outline-2 outline-offset-2 outline-signal" : "opacity-50"}
                  />
                  <span class="mt-1 flex items-center justify-center gap-1">
                    <Show when={match.outcome !== "unknown"} fallback="?">
                      <Triangle up={match.outcome === "win"} />{match.outcome === "win" ? "V" : "D"}
                    </Show>
                  </span>
                </button>
              </li>
            );
          }}
        </For>
      </ul>
      <button
        type="button" aria-pressed={props.listing} aria-label={t("Toutes les parties")} title={t("Toutes les parties")}
        class="grid size-12 shrink-0 place-items-center rounded-sm" classList={{ "bg-base-content text-base-100": props.listing, "bg-panel text-muted hover:text-base-content": !props.listing }}
        onClick={() => { props.onList(!props.listing); }}
      >
        <Icon name="search" size={20} />
      </button>
    </div>
  );
}
