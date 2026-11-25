import { For, Show, type JSX } from "solid-js";

import {
  formatGameTime,
  formatGold,
  formatGoldDiff,
  formatModifierPercent,
} from "../shared/format";
import type {
  InGameState,
  OverlayConfig,
  OverlayWidget,
  PlayerSnapshot,
} from "../shared/types";

interface OverlayViewProps {
  readonly state: InGameState | null;
  readonly config: OverlayConfig;
  readonly onRerollAugments: () => void;
}

function enemyPlayers(players: readonly PlayerSnapshot[]): readonly PlayerSnapshot[] {
  const allyTeam = players.find((player) => player.isLocalPlayer)?.team ?? "ORDER";
  return players.filter((player) => player.team !== allyTeam);
}

function isWidgetEnabled(config: OverlayConfig, widget: OverlayWidget): boolean {
  return config.enabledWidgets.includes(widget);
}

function GoldDiffWidget(props: { readonly game: InGameState }): JSX.Element {
  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex items-center justify-between">
        <span class="text-xs uppercase tracking-wider text-base-content/60">
          Différence de gold équipe
        </span>
        <span class="badge badge-neutral badge-sm tabular-nums">
          {formatGameTime(props.game.gameTimeSec)}
        </span>
      </div>
      <div class="mt-2 flex items-baseline justify-between">
        <span
          class="text-2xl font-bold tabular-nums"
          classList={{
            "text-success": props.game.teamGoldDiff >= 0,
            "text-error": props.game.teamGoldDiff < 0,
          }}
        >
          {formatGoldDiff(props.game.teamGoldDiff)}
        </span>
        <span class="text-xs text-base-content/70 tabular-nums">
          En poche : <strong class="text-accent">{formatGold(props.game.currentGold)}</strong>
          {props.game.atFountain ? " • Fontaine" : ""}
        </span>
      </div>
      <div class="mt-3 space-y-1.5">
        <For each={enemyPlayers(props.game.players)}>
          {(enemy) => (
            <div class="flex items-center justify-between text-xs">
              <span class="font-medium">
                {enemy.champion} <span class="text-base-content/50">Niv. {enemy.level}</span>
              </span>
              <span class="max-w-[65%] truncate text-right text-base-content/70 tabular-nums">
                {enemy.items.map((entry) => entry.name).join(" • ")} (
                {formatGold(enemy.equippedGold)})
              </span>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}

function ObjectivesWidget(props: { readonly game: InGameState }): JSX.Element {
  return (
    <section class="scio-surface rounded-box p-3">
      <p class="text-xs uppercase tracking-wider text-base-content/60">Timers objectifs épiques</p>
      <div class="mt-2 space-y-1.5">
        <For each={props.game.objectives}>
          {(obj) => (
            <div class="flex items-center justify-between text-sm">
              <span>{obj.name}</span>
              <div class="flex items-center gap-2 tabular-nums">
                <span
                  class="badge badge-xs"
                  classList={{
                    "badge-success": obj.secondsUntilSpawn === 0,
                    "badge-warning": obj.secondsUntilSpawn > 0 && obj.secondsUntilSpawn <= 60,
                    "badge-ghost": obj.secondsUntilSpawn > 60,
                  }}
                >
                  {obj.status}
                </span>
                <span class="font-semibold">
                  {obj.secondsUntilSpawn === 0 ? "ACTIF" : formatGameTime(obj.secondsUntilSpawn)}
                </span>
              </div>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}

function BackBuyWidget(props: { readonly game: InGameState }): JSX.Element {
  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex items-center justify-between">
        <span class="text-xs uppercase tracking-wider text-base-content/60">
          Panier au back • {props.game.activeChampion}
        </span>
        <span class="text-xs text-base-content/60 tabular-nums">
          {props.game.freeItemSlots} slots libres
        </span>
      </div>
      <p class="mt-2 text-sm text-base-content/80 tabular-nums">
        Or disponible :{" "}
        <span class="font-semibold text-accent">{formatGold(props.game.currentGold)}</span>
      </p>
      <p class="mt-1 text-xs text-base-content/60">
        Recommandations d&apos;items &amp; composants activées en Phase 3.
      </p>
    </section>
  );
}

function SummonersWidget(props: { readonly game: InGameState }): JSX.Element {
  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex items-center justify-between">
        <span class="text-xs uppercase tracking-wider text-base-content/60">
          Sorts d&apos;invocateur ennemis
        </span>
        <Show when={props.game.aramModifiers}>
          {(mods) => (
            <span class="badge badge-info badge-xs tabular-nums">
              +{mods().summonerHaste} Haste
            </span>
          )}
        </Show>
      </div>
      <div class="mt-2 space-y-1">
        <For each={enemyPlayers(props.game.players)}>
          {(enemy) => (
            <div class="flex items-center justify-between text-xs">
              <span class="font-medium">{enemy.champion}</span>
              <span class="text-base-content/70">
                {enemy.summoners[0]} / {enemy.summoners[1]}
              </span>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}

function AramMayhemWidget(props: {
  readonly game: InGameState;
  readonly onRerollAugments: () => void;
}): JSX.Element {
  return (
    <section class="scio-surface rounded-box p-3 md:col-span-2">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="text-xs uppercase tracking-wider text-base-content/60">
          Équilibrage ARAM {props.game.mayhem === null ? "" : "& Augments Mayhem"}
        </span>
        <Show when={props.game.aramModifiers}>
          {(mods) => (
            <div class="flex flex-wrap gap-2 text-xs tabular-nums">
              <span>Dégâts {formatModifierPercent(mods().dmgDealt)}</span>
              <span>Subis {formatModifierPercent(mods().dmgTaken)}</span>
              <span>Boucliers {formatModifierPercent(mods().shielding)}</span>
              <span>Haste {mods().abilityHaste}</span>
            </div>
          )}
        </Show>
      </div>

      <Show when={props.game.mayhem}>
        {(mayhem) => (
          <div class="mt-3 space-y-2">
            <div class="flex items-center justify-between">
              <span class="text-xs text-base-content/70">
                Acquises : {mayhem().pickedAugments.map((aug) => aug.name).join(", ")}
              </span>
              <button
                type="button"
                class="btn btn-xs btn-accent"
                disabled={mayhem().rerollsRemaining === 0}
                onClick={() => {
                  props.onRerollAugments();
                }}
              >
                Reroll ({mayhem().rerollsRemaining})
              </button>
            </div>
            <div class="grid gap-2 sm:grid-cols-3">
              <For each={mayhem().offeredAugments}>
                {(aug) => (
                  <div class="rounded-box bg-base-200/80 p-2 border border-base-300">
                    <div class="flex items-center justify-between gap-1">
                      <span class="text-xs font-semibold">{aug.name}</span>
                      <span class="badge badge-outline badge-xs">{aug.tier}</span>
                    </div>
                    <p class="mt-1 text-xs text-base-content/70">{aug.summary}</p>
                  </div>
                )}
              </For>
            </div>
          </div>
        )}
      </Show>
    </section>
  );
}

export function OverlayView(props: OverlayViewProps): JSX.Element {
  return (
    <Show
      when={props.state}
      fallback={
        <div class="scio-surface rounded-box p-4 text-sm text-base-content/70">
          Overlay en veille — aucune partie active.
        </div>
      }
    >
      {(game) => (
        <div class="grid gap-3 md:grid-cols-2" style={{ opacity: String(props.config.opacity) }}>
          <Show when={isWidgetEnabled(props.config, "goldDiff")}>
            <GoldDiffWidget game={game()} />
          </Show>
          <Show when={isWidgetEnabled(props.config, "objectives") && game().objectives.length > 0}>
            <ObjectivesWidget game={game()} />
          </Show>
          <Show when={isWidgetEnabled(props.config, "items")}>
            <BackBuyWidget game={game()} />
          </Show>
          <Show when={isWidgetEnabled(props.config, "summoners")}>
            <SummonersWidget game={game()} />
          </Show>
          <Show when={isWidgetEnabled(props.config, "mayhem") && game().aramModifiers !== null}>
            <AramMayhemWidget game={game()} onRerollAugments={props.onRerollAugments} />
          </Show>
        </div>
      )}
    </Show>
  );
}
