import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, itemIconUrl, roleIconUrl, roleKey, summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type {
  ChampSelectBundle,
  DraftPick,
  PoolRoleKey,
  ResolvedItemRef,
  SkillKey,
} from "../shared/types";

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

function ItemStep(props: { readonly label: string; readonly items: readonly ResolvedItemRef[]; readonly alternatives?: boolean }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <span class="scio-label">{props.label}</span>
      <div class="flex items-start gap-1.5">
        <For each={props.items}>
          {(item, idx) => (
            <>
              <Show when={props.alternatives === true && idx() > 0}>
                <span class="mt-3 text-[10px] text-muted">ou</span>
              </Show>
              <div class="flex w-12 flex-col items-center gap-1" title={item.name}>
                <GameIcon src={itemIconUrl(item.id)} label={item.name} size={40} class="ring-1 ring-frame" />
                <Show when={item.totalGold > 0}>
                  <span class="text-[11px] font-semibold text-gold tabular-nums">{item.totalGold.toLocaleString("fr-FR")}</span>
                </Show>
              </div>
            </>
          )}
        </For>
      </div>
    </div>
  );
}

const SKILL_ROWS: readonly SkillKey[] = ["Q", "W", "E", "R"];

function SkillOrderGrid(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="space-y-1.5">
      <div class="flex items-center gap-2">
        <span class="scio-label">Compétences</span>
        <div class="flex items-center gap-1 text-xs font-bold">
          <For each={props.priority}>
            {(key, idx) => (
              <>
                <Show when={idx() > 0}>
                  <span class="text-muted">›</span>
                </Show>
                <span classList={{ "text-accent": idx() === 0 }}>{key}</span>
              </>
            )}
          </For>
        </div>
      </div>
      <Show when={props.order.length > 0}>
        <div class="inline-grid gap-px" style={{ "grid-template-columns": `16px repeat(${String(props.order.length)}, 20px)` }}>
          <For each={SKILL_ROWS}>
            {(row) => (
              <>
                <span class="text-[10px] font-bold leading-5 text-base-content/70">{row}</span>
                <For each={props.order}>
                  {(key, idx) => (
                    <span
                      class="flex h-5 items-center justify-center text-[10px] font-bold tabular-nums"
                      classList={{
                        "bg-accent/25 text-accent": key === row && row !== "R",
                        "bg-primary/25 text-primary": key === row && row === "R",
                        "bg-base-300/60 text-transparent": key !== row,
                      }}
                    >
                      {idx() + 1}
                    </span>
                  )}
                </For>
              </>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

export function BuildOverviewCard(props: { readonly bundle: ChampSelectBundle }): JSX.Element {
  const core = (): readonly ResolvedItemRef[] => props.bundle.coreItems;

  return (
    <div class="scio-panel flex flex-wrap items-start gap-x-8 gap-y-4 p-4">
      <Show when={props.bundle.starterItems.length > 0}>
        <ItemStep label="Départ" items={props.bundle.starterItems} />
      </Show>
      <Show when={props.bundle.bootsItems.length > 0}>
        <ItemStep label="Bottes" items={props.bundle.bootsItems} alternatives />
      </Show>
      <Show when={core().length > 0}>
        <ItemStep label="Build principal" items={core()} />
      </Show>
      <Show when={props.bundle.meta.summonerSpells}>
        {(spells) => (
          <div class="space-y-1.5">
            <span class="scio-label">Sorts</span>
            <div class="flex gap-1.5">
              <For each={spells()}>
                {(id) => <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={40} title={summonerSpellName(id)} class="ring-1 ring-frame" />}
              </For>
            </div>
          </div>
        )}
      </Show>
      <Show when={props.bundle.meta.skillPriority.length > 0}>
        <SkillOrderGrid priority={props.bundle.meta.skillPriority} order={props.bundle.meta.skillOrder.slice(0, 18)} />
      </Show>
    </div>
  );
}
