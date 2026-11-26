import { createSignal, For, Match, Show, Switch, type JSX } from "solid-js";

import { formatModeLabel } from "../shared/format";
import type {
  ChampSelectBundle,
  ChampSelectState,
  GameMode,
  RunePageRecommendation,
} from "../shared/types";
import {
  AramChampSelectSection,
  BuildOverviewCard,
  CountersPanel,
  DraftTeamColumn,
  RuneCard,
} from "./ChampSelectCards";

type ChampSelectTab = "build" | "counters";

interface ChampSelectViewProps {
  readonly state: ChampSelectState | null;
  readonly gameMode: GameMode | null;
  readonly bundle: ChampSelectBundle | null;
  readonly opponentOverride: string | null;
  readonly isLoadingScreen: boolean;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly onImportRunes: (page: RunePageRecommendation | null) => void;
}

function DraftHeaderBar(props: {
  readonly cs: ChampSelectState;
  readonly gameMode: GameMode | null;
  readonly effectiveOpponent: string;
  readonly opponentOverride: string | null;
  readonly isAram: boolean;
  readonly tab: ChampSelectTab;
  readonly counterCount: number;
  readonly onResetOpponent: () => void;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <p class="text-xs uppercase tracking-wider text-base-content/60">
          {formatModeLabel(props.gameMode)} • {props.cs.assignedRole}
        </p>
        <div class="flex flex-wrap items-center gap-2">
          <h2 class="text-lg font-semibold">
            {props.cs.localChampion} <span class="text-base-content/50">vs</span>{" "}
            <span class="text-error">{props.effectiveOpponent}</span>
          </h2>
          <Show when={props.opponentOverride !== null}>
            <button
              type="button"
              class="btn btn-xs btn-ghost"
              onClick={() => {
                props.onResetOpponent();
              }}
            >
              Auto ({props.cs.detectedOpponent})
            </button>
          </Show>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        <Show when={!props.isAram}>
          <div class="tabs tabs-box tabs-xs bg-base-100">
            <button
              type="button"
              class="tab"
              classList={{ "tab-active": props.tab === "build" }}
              onClick={() => {
                props.onSelectTab("build");
              }}
            >
              Build &amp; Runes
            </button>
            <button
              type="button"
              class="tab"
              classList={{ "tab-active": props.tab === "counters" }}
              onClick={() => {
                props.onSelectTab("counters");
              }}
            >
              Counters ({props.counterCount})
            </button>
          </div>
        </Show>
        <For each={props.cs.bans}>
          {(ban) => <span class="badge badge-outline badge-xs">Ban {ban}</span>}
        </For>
      </div>
    </div>
  );
}

function ActiveChampSelectBody(props: {
  readonly cs: ChampSelectState;
  readonly viewProps: ChampSelectViewProps;
  readonly tab: ChampSelectTab;
  readonly isAram: boolean;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  const effectiveOpponent = (): string =>
    props.viewProps.opponentOverride ??
    props.viewProps.bundle?.opponentName ??
    props.cs.detectedOpponent;

  return (
    <div class="space-y-4">
      <div class="grid gap-4 lg:grid-cols-3">
        <div class="card bg-base-200 border border-base-300 lg:col-span-2">
          <div class="card-body gap-4 p-4">
            <DraftHeaderBar
              cs={props.cs}
              gameMode={props.viewProps.gameMode}
              effectiveOpponent={effectiveOpponent()}
              opponentOverride={props.viewProps.opponentOverride}
              isAram={props.isAram}
              tab={props.tab}
              counterCount={props.viewProps.bundle?.counters.length ?? 0}
              onResetOpponent={() => {
                props.viewProps.onSelectOpponent(null);
              }}
              onSelectTab={props.onSelectTab}
            />
            <div class="grid gap-3 sm:grid-cols-2">
              <DraftTeamColumn
                title="Alliés"
                accentClass="text-info"
                picks={props.cs.allies}
                highlightChampion=""
                selectable={false}
              />
              <DraftTeamColumn
                title="Ennemis"
                accentClass="text-error"
                picks={props.cs.enemies}
                highlightChampion={effectiveOpponent()}
                selectable={!props.isAram}
                onSelectChampion={(champ) => {
                  props.viewProps.onSelectOpponent(
                    champ === props.cs.detectedOpponent ? null : champ,
                  );
                }}
              />
            </div>
          </div>
        </div>
        <RuneCard
          state={props.cs}
          runePage={props.viewProps.bundle?.meta.runePage ?? null}
          onImportRunes={props.viewProps.onImportRunes}
        />
      </div>

      <Show when={props.isAram}>
        <AramChampSelectSection
          modifiers={props.viewProps.bundle?.aramModifiers ?? null}
          synergies={props.viewProps.bundle?.meta.augmentSynergies ?? []}
        />
      </Show>

      <Show when={props.viewProps.bundle}>
        {(bundle) => (
          <Switch>
            <Match when={props.tab === "build" || props.isAram}>
              <BuildOverviewCard bundle={bundle()} />
            </Match>
            <Match when={props.tab === "counters" && !props.isAram}>
              <CountersPanel opponentName={effectiveOpponent()} counters={bundle().counters} />
            </Match>
          </Switch>
        )}
      </Show>
    </div>
  );
}

export function ChampSelectView(props: ChampSelectViewProps): JSX.Element {
  const [tab, setTab] = createSignal<ChampSelectTab>("build");
  const isAramMode = (): boolean =>
    props.gameMode === "aram" || props.gameMode === "aramMayhem";

  return (
    <Show
      when={props.state}
      fallback={
        <div class="card bg-base-200 border border-base-300">
          <div class="card-body py-10 text-center">
            <h2 class="text-base font-semibold">
              {props.isLoadingScreen
                ? "Chargement de la partie — Compagnon Champ Select masqué"
                : "En attente d'une sélection de champion"}
            </h2>
            <p class="text-sm text-base-content/65">
              {props.isLoadingScreen
                ? "L'overlay In-Game s'affichera automatiquement à l'entrée en jeu."
                : "Lancez une draft ou activez le scénario Champ Select dans la barre debug."}
            </p>
          </div>
        </div>
      }
    >
      {(cs) => (
        <ActiveChampSelectBody
          cs={cs()}
          viewProps={props}
          tab={tab()}
          isAram={isAramMode()}
          onSelectTab={(next) => {
            setTab(next);
          }}
        />
      )}
    </Show>
  );
}
