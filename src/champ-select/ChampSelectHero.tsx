import { For, Show, type JSX } from "solid-js";

import { formatModeLabel, formatRoleLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, championSplashUrl } from "../shared/icons";
import type { ChampSelectState, GameMode, PoolRoleKey } from "../shared/types";
import { RoleIcon } from "./ChampSelectCards";

const RIFT_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];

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

function RoleSelectorStrip(props: {
  readonly activeRole: PoolRoleKey | null;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-1" role="group" aria-label="Sélection du rôle">
      <For each={RIFT_ROLES}>
        {(role) => (
          <button
            type="button"
            class="flex items-center gap-1 rounded-sm px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wider transition-colors"
            classList={{
              "bg-accent/25 text-accent ring-1 ring-accent/70": props.activeRole === role,
              "bg-base-100/75 text-base-content/65 ring-1 ring-line hover:text-base-content": props.activeRole !== role,
            }}
            onClick={() => { props.onSelectRole(role); }}
          >
            <RoleIcon role={role} size={12} />
            <span>{formatRoleLabel(role)}</span>
          </button>
        )}
      </For>
    </div>
  );
}

export function MatchupHero(props: {
  readonly cs: ChampSelectState;
  readonly gameMode: GameMode | null;
  readonly activeRole: PoolRoleKey | null;
  readonly opponent: string;
  readonly opponentOverride: string | null;
  readonly isAram: boolean;
  readonly onResetOpponent: () => void;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  return (
    <div class="relative min-h-40 overflow-hidden rounded-box border border-line bg-base-200">
      <SplashHalf champion={props.cs.localChampion} side="left" />
      <Show when={!props.isAram && props.opponent !== "En attente"}>
        <SplashHalf champion={props.opponent} side="right" />
      </Show>
      <div class="absolute inset-0 bg-[linear-gradient(90deg,rgba(1,10,19,0.2)_0%,rgba(1,10,19,0.85)_45%,rgba(1,10,19,0.85)_55%,rgba(1,10,19,0.2)_100%)]" />
      <div class="absolute inset-0 bg-[linear-gradient(0deg,rgba(1,10,19,0.95)_0%,transparent_60%)]" />
      <div class="relative flex min-h-40 flex-col justify-between gap-3 p-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <span class="text-[11px] font-semibold uppercase tracking-[0.18em] text-accent">{formatModeLabel(props.gameMode)}</span>
          <BanStrip bans={props.cs.bans} />
        </div>
        <div class="flex flex-wrap items-end justify-between gap-4">
          <div class="flex items-center gap-3">
            <GameIcon src={championIconUrl(props.cs.localChampion)} label={props.cs.localChampion} size={52} round class="ring-2 ring-accent" />
            <div class="space-y-1">
              <div class="text-2xl font-bold leading-tight">{props.cs.localChampion}</div>
              <Show
                when={!props.isAram}
                fallback={
                  <div class="flex items-center gap-1.5 text-[11px] uppercase tracking-wider text-base-content/70">
                    {props.cs.assignedRole}
                  </div>
                }
              >
                <RoleSelectorStrip activeRole={props.activeRole} onSelectRole={props.onSelectRole} />
              </Show>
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
