import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, roleIconUrl, roleKey } from "../shared/icons";
import type { DraftPick, PoolRoleKey } from "../shared/types";

export { BuildOverviewCard } from "./BuildOverviewCard";
export { AramChampSelectSection, CountersPanel } from "./ChampSelectSecondary";
export { RuneCard } from "./RuneCard";

export function RoleIcon(props: { readonly role: string; readonly size: number }): JSX.Element {
  const key = (): PoolRoleKey | null => roleKey(props.role);
  return (
    <Show when={key()} fallback={<span style={{ width: `${String(props.size)}px` }} />}>
      {(role) => (
        <img
          src={roleIconUrl(role())}
          alt={props.role}
          title={props.role}
          draggable={false}
          class="opacity-70"
          style={{ width: `${String(props.size)}px`, height: `${String(props.size)}px` }}
        />
      )}
    </Show>
  );
}

function PickRow(props: {
  readonly pick: DraftPick;
  readonly side: "ally" | "enemy";
  readonly highlighted: boolean;
}): JSX.Element {
  return (
    <div class="flex items-center gap-2.5">
      <RoleIcon role={props.pick.role} size={16} />
      <GameIcon
        src={championIconUrl(props.pick.champion)}
        label={props.pick.champion}
        size={34}
        round
        class={props.side === "ally" ? "ring-1 ring-primary/50" : "ring-1 ring-error/50"}
      />
      <span class="truncate text-sm" classList={{ "font-semibold": props.highlighted }}>
        {props.pick.champion}
      </span>
      <Show when={props.pick.isLocalPlayer}>
        <span class="ml-auto text-[10px] font-semibold tracking-wider text-accent">TOI</span>
      </Show>
    </div>
  );
}

export function DraftTeamColumn(props: {
  readonly side: "ally" | "enemy";
  readonly picks: readonly DraftPick[];
  readonly highlightChampion: string;
  readonly selectable: boolean;
  readonly onSelectChampion?: (champion: string) => void;
}): JSX.Element {
  return (
    <div class="space-y-1">
      <div class="flex items-center justify-between px-2">
        <span class="scio-label" classList={{ "text-primary": props.side === "ally", "text-error": props.side === "enemy" }}>
          {props.side === "ally" ? "Ton équipe" : "Équipe ennemie"}
        </span>
        <Show when={props.selectable}>
          <span class="text-[10px] text-muted">Clique un ennemi pour changer de vis-à-vis</span>
        </Show>
      </div>
      <For each={props.picks}>
        {(pick) => (
          <Show
            when={props.selectable && props.onSelectChampion !== undefined}
            fallback={
              <div class="rounded-sm px-2 py-1.5" classList={{ "bg-accent/10 ring-1 ring-accent/40": pick.isLocalPlayer }}>
                <PickRow pick={pick} side={props.side} highlighted={pick.isLocalPlayer} />
              </div>
            }
          >
            <button
              type="button"
              class="w-full rounded-sm px-2 py-1.5 text-left transition-colors"
              classList={{
                "bg-error/15 ring-1 ring-error/50": pick.champion === props.highlightChampion,
                "hover:bg-base-content/5": pick.champion !== props.highlightChampion,
              }}
              onClick={() => { props.onSelectChampion?.(pick.champion); }}
            >
              <PickRow pick={pick} side={props.side} highlighted={pick.champion === props.highlightChampion} />
            </button>
          </Show>
        )}
      </For>
    </div>
  );
}
