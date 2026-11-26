import { For, Show, type JSX } from "solid-js";

import { formatGold, formatWinRate } from "../shared/format";
import { runePerkName, runeTreeName, summonerSpellName } from "../shared/runes";
import type {
  ChampSelectBundle,
  ChampSelectState,
  DraftPick,
  ResolvedItemRef,
  RunePageRecommendation,
} from "../shared/types";

export { AramChampSelectSection, CountersPanel } from "./ChampSelectSecondary";

export function DraftTeamColumn(props: {
  readonly title: string;
  readonly accentClass: string;
  readonly picks: readonly DraftPick[];
  readonly highlightChampion: string;
  readonly selectable: boolean;
  readonly onSelectChampion?: (champion: string) => void;
}): JSX.Element {
  return (
    <div class="rounded-box bg-base-100 p-3 border border-base-300">
      <div class="mb-2 flex items-center justify-between">
        <p class={`text-xs font-semibold uppercase ${props.accentClass}`}>{props.title}</p>
        <Show when={props.selectable}>
          <span class="text-[10px] text-base-content/55">1 clic = vis-à-vis</span>
        </Show>
      </div>
      <ul class="space-y-1 text-sm">
        <For each={props.picks}>
          {(pick) => (
            <li>
              <Show
                when={props.selectable && props.onSelectChampion !== undefined}
                fallback={
                  <div
                    class="flex items-center justify-between rounded px-2 py-1"
                    classList={{ "bg-primary/15 font-semibold": pick.isLocalPlayer }}
                  >
                    <span>{pick.champion}</span>
                    <span class="text-xs text-base-content/60">{pick.role}</span>
                  </div>
                }
              >
                <button
                  type="button"
                  class="flex w-full items-center justify-between rounded px-2 py-1 text-left transition-colors"
                  classList={{
                    "bg-error/20 font-semibold border border-error/45":
                      pick.champion === props.highlightChampion,
                    "hover:bg-base-200 border border-transparent":
                      pick.champion !== props.highlightChampion,
                  }}
                  onClick={() => {
                    props.onSelectChampion?.(pick.champion);
                  }}
                >
                  <span>{pick.champion}</span>
                  <span class="text-xs text-base-content/60">{pick.role}</span>
                </button>
              </Show>
            </li>
          )}
        </For>
      </ul>
    </div>
  );
}

function ItemBadgeList(props: {
  readonly label: string;
  readonly items: readonly ResolvedItemRef[];
}): JSX.Element {
  return (
    <div class="space-y-1">
      <p class="text-[11px] uppercase tracking-wider text-base-content/60">{props.label}</p>
      <div class="flex flex-wrap gap-1.5">
        <For each={props.items}>
          {(item) => (
            <span class="badge badge-neutral badge-sm tabular-nums">
              {item.name}
              <Show when={item.totalGold > 0}>
                <span class="ml-1 text-accent">{formatGold(item.totalGold)}</span>
              </Show>
            </span>
          )}
        </For>
      </div>
    </div>
  );
}

export function BuildOverviewCard(props: { readonly bundle: ChampSelectBundle }): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body gap-3 p-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <p class="text-xs font-semibold uppercase tracking-wider text-base-content/65">
            Plan de Build &amp; Sorts
          </p>
          <Show when={props.bundle.meta.summonerSpells}>
            {(spells) => (
              <span class="badge badge-info badge-outline badge-sm">
                {summonerSpellName(spells()[0])} + {summonerSpellName(spells()[1])}
              </span>
            )}
          </Show>
        </div>

        <Show when={props.bundle.starterItems.length > 0}>
          <ItemBadgeList label="Départ" items={props.bundle.starterItems} />
        </Show>
        <Show when={props.bundle.bootsItems.length > 0}>
          <ItemBadgeList label="Bottes" items={props.bundle.bootsItems} />
        </Show>
        <Show when={props.bundle.coreItems.length > 0}>
          <ItemBadgeList label="Core Build" items={props.bundle.coreItems} />
        </Show>

        <Show when={props.bundle.meta.skillPriority.length > 0}>
          <div class="flex flex-wrap items-center justify-between gap-2 rounded bg-base-100 px-3 py-2 text-xs border border-base-300">
            <span>
              Priorité sorts :{" "}
              <strong class="text-primary">{props.bundle.meta.skillPriority.join(" > ")}</strong>
            </span>
            <Show when={props.bundle.meta.skillOrder.length > 0}>
              <span class="text-base-content/70 tabular-nums">
                Niv. 1–6 : {props.bundle.meta.skillOrder.slice(0, 6).join(" → ")}
              </span>
            </Show>
          </div>
        </Show>
      </div>
    </div>
  );
}

function normalizeRunePageName(name: string): string {
  return name.replace(/^Scio\s*[•-]\s*/iu, "").trim().toLowerCase();
}

export function RuneCard(props: {
  readonly state: ChampSelectState;
  readonly runePage: RunePageRecommendation | null;
  readonly onImportRunes: (page: RunePageRecommendation | null) => void;
}): JSX.Element {
  const title = (): string => props.runePage?.name ?? props.state.runePageName;
  const isImported = (): boolean => {
    if (!props.state.runesImported) {
      return false;
    }
    if (props.runePage === null) {
      return true;
    }
    return normalizeRunePageName(props.state.runePageName) === normalizeRunePageName(props.runePage.name);
  };

  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body justify-between gap-3 p-4">
        <div class="space-y-2">
          <div class="flex flex-wrap items-center justify-between gap-1.5">
            <p class="text-xs uppercase tracking-wider text-base-content/60">Runes du matchup</p>
            <Show when={props.runePage?.matchupSpecific === true}>
              <span class="badge badge-accent badge-xs">Matchup spécifique</span>
            </Show>
          </div>
          <p class="text-sm font-semibold">{title()}</p>

          <Show when={props.runePage}>
            {(page) => (
              <div class="space-y-1.5 text-xs">
                <div class="flex items-center justify-between text-base-content/75 tabular-nums">
                  <span>
                    {runeTreeName(page().primaryStyleId)} / {runeTreeName(page().subStyleId)}
                  </span>
                  <span class="text-success">WR {formatWinRate(page().winRate)}</span>
                </div>
                <div class="flex flex-wrap gap-1">
                  <For each={page().selectedPerkIds}>
                    {(perkId, idx) => (
                      <span
                        class="badge badge-xs"
                        classList={{ "badge-primary": idx() === 0, "badge-ghost": idx() > 0 }}
                      >
                        {runePerkName(perkId)}
                      </span>
                    )}
                  </For>
                </div>
                <Show when={page().statShardIds.length > 0}>
                  <p class="text-[11px] text-base-content/60">
                    Fragments : {page().statShardIds.map((id) => runePerkName(id)).join(" • ")}
                  </p>
                </Show>
              </div>
            )}
          </Show>

          <p class="text-[11px] text-base-content/55">
            Import LCU uniquement sur clic explicite (conforme Riot / Vanguard).
          </p>
        </div>

        <button
          type="button"
          class="btn btn-sm"
          classList={{
            "btn-success": isImported(),
            "btn-primary": !isImported(),
          }}
          onClick={() => {
            props.onImportRunes(props.runePage);
          }}
        >
          {isImported() ? "Runes importées" : "Importer les runes (1 clic)"}
        </button>
      </div>
    </div>
  );
}
