import { createSignal, For, Match, Show, Switch, type JSX } from "solid-js";

import { formatModeLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, championSplashUrl } from "../shared/icons";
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
  RoleIcon,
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

function SplashHalf(props: { readonly champion: string; readonly side: "left" | "right" }): JSX.Element {
  return (
    <Show when={championSplashUrl(props.champion)}>
      {(src) => (
        <img
          src={src()}
          alt=""
          draggable={false}
          class="absolute inset-y-0 h-full w-1/2 object-cover opacity-55"
          classList={{ "left-0 object-[50%_25%]": props.side === "left", "right-0 -scale-x-100 object-[50%_25%]": props.side === "right" }}
          onError={(event) => { event.currentTarget.style.display = "none"; }}
        />
      )}
    </Show>
  );
}

function BanStrip(props: { readonly bans: readonly string[] }): JSX.Element {
  return (
    <Show when={props.bans.length > 0}>
      <div class="flex items-center gap-1.5" title="Bannis">
        <span class="scio-label text-base-content/50">Bans</span>
        <For each={props.bans}>
          {(ban) => (
            <span class="relative" title={ban}>
              <GameIcon src={championIconUrl(ban)} label={ban} size={22} round class="opacity-60 grayscale" />
              <span class="absolute top-1/2 left-0 h-px w-full -rotate-45 bg-error" />
            </span>
          )}
        </For>
      </div>
    </Show>
  );
}

function MatchupHero(props: {
  readonly cs: ChampSelectState;
  readonly gameMode: GameMode | null;
  readonly opponent: string;
  readonly opponentOverride: string | null;
  readonly isAram: boolean;
  readonly onResetOpponent: () => void;
}): JSX.Element {
  return (
    <div class="relative h-40 overflow-hidden rounded-box border border-line bg-base-200">
      <SplashHalf champion={props.cs.localChampion} side="left" />
      <Show when={!props.isAram}>
        <SplashHalf champion={props.opponent} side="right" />
      </Show>
      <div class="absolute inset-0 bg-[linear-gradient(90deg,rgba(1,10,19,0.2)_0%,rgba(1,10,19,0.85)_45%,rgba(1,10,19,0.85)_55%,rgba(1,10,19,0.2)_100%)]" />
      <div class="absolute inset-0 bg-[linear-gradient(0deg,rgba(1,10,19,0.95)_0%,transparent_60%)]" />
      <div class="relative flex h-full flex-col justify-between p-4">
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] font-semibold uppercase tracking-[0.18em] text-accent">{formatModeLabel(props.gameMode)}</span>
          <BanStrip bans={props.cs.bans} />
        </div>
        <div class="flex items-end justify-between gap-4">
          <div class="flex items-center gap-3">
            <GameIcon src={championIconUrl(props.cs.localChampion)} label={props.cs.localChampion} size={52} round class="ring-2 ring-accent" />
            <div>
              <div class="flex items-center gap-1.5 text-[11px] uppercase tracking-wider text-base-content/70">
                <RoleIcon role={props.cs.assignedRole} size={14} />
                {props.cs.assignedRole}
              </div>
              <div class="text-2xl font-bold leading-tight">{props.cs.localChampion}</div>
            </div>
          </div>
          <Show when={!props.isAram}>
            <span class="pb-2 text-sm font-bold tracking-[0.3em] text-accent/80">VS</span>
            <div class="flex items-center gap-3 text-right">
              <div>
                <div class="text-[11px] uppercase tracking-wider text-base-content/70">
                  <Show when={props.opponentOverride !== null} fallback="Vis-à-vis détecté">
                    <button type="button" class="link link-hover text-accent" onClick={() => { props.onResetOpponent(); }}>
                      Revenir à {props.cs.detectedOpponent}
                    </button>
                  </Show>
                </div>
                <div class="text-2xl font-bold leading-tight text-error">{props.opponent}</div>
              </div>
              <GameIcon src={championIconUrl(props.opponent)} label={props.opponent} size={52} round class="ring-2 ring-error" />
            </div>
          </Show>
        </div>
      </div>
    </div>
  );
}

function ViewTabs(props: {
  readonly tab: ChampSelectTab;
  readonly counterCount: number;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  return (
    <div class="flex gap-5 border-b border-line">
      <For each={[["build", "Build & runes"], ["counters", `Counters (${String(props.counterCount)})`]] as const}>
        {([id, label]) => (
          <button
            type="button"
            class="-mb-px border-b-2 pb-2 text-sm font-semibold transition-colors"
            classList={{
              "border-accent text-base-content": props.tab === id,
              "border-transparent text-base-content/55 hover:text-base-content": props.tab !== id,
            }}
            onClick={() => { props.onSelectTab(id); }}
          >
            {label}
          </button>
        )}
      </For>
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
    props.viewProps.opponentOverride ?? props.viewProps.bundle?.opponentName ?? props.cs.detectedOpponent;

  return (
    <div class="space-y-4">
      <MatchupHero
        cs={props.cs}
        gameMode={props.viewProps.gameMode}
        opponent={effectiveOpponent()}
        opponentOverride={props.viewProps.opponentOverride}
        isAram={props.isAram}
        onResetOpponent={() => { props.viewProps.onSelectOpponent(null); }}
      />
      <div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(300px,0.9fr)]">
        <div class="scio-panel py-3 lg:col-span-2">
          <div class="grid gap-x-4 gap-y-3 px-2 sm:grid-cols-2">
            <DraftTeamColumn side="ally" picks={props.cs.allies} highlightChampion="" selectable={false} />
            <DraftTeamColumn
              side="enemy"
              picks={props.cs.enemies}
              highlightChampion={effectiveOpponent()}
              selectable={!props.isAram}
              onSelectChampion={(champ) => {
                props.viewProps.onSelectOpponent(champ === props.cs.detectedOpponent ? null : champ);
              }}
            />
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
          <div class="space-y-3">
            <Show when={!props.isAram}>
              <ViewTabs tab={props.tab} counterCount={bundle().counters.length} onSelectTab={props.onSelectTab} />
            </Show>
            <Switch>
              <Match when={props.tab === "build" || props.isAram}>
                <BuildOverviewCard bundle={bundle()} />
              </Match>
              <Match when={props.tab === "counters" && !props.isAram}>
                <CountersPanel opponentName={effectiveOpponent()} counters={bundle().counters} />
              </Match>
            </Switch>
          </div>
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
        <div class="scio-panel px-6 py-14 text-center">
          <div>
            <h2 class="text-base font-semibold">
              {props.isLoadingScreen
                ? "Chargement de la partie"
                : "Pas de sélection des champions en cours"}
            </h2>
            <p class="mt-1 text-sm text-base-content/60">
              {props.isLoadingScreen
                ? "L'overlay s'affichera tout seul dès ton arrivée sur la carte."
                : "Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection."}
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
