import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type { BanSuggestion, DraftCoach, PoolPick } from "../shared/types";

function PoolRow(props: { readonly pick: PoolPick }): JSX.Element {
  const winRate = (): number | null => props.pick.matchupWinRate ?? props.pick.baselineWinRate;
  return (
    <div
      class="flex items-start gap-3 rounded-sm px-3 py-2"
      classList={{ "bg-accent/10 ring-1 ring-accent/60": props.pick.isCurrent, "bg-base-100 ring-1 ring-line": !props.pick.isCurrent }}
    >
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={38} round />
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="flex items-center gap-1.5">
          <span class="truncate text-sm font-semibold">{props.pick.championName}</span>
          <Show when={props.pick.isCurrent}>
            <span class="text-[10px] font-semibold tracking-wider text-accent">ACTUEL</span>
          </Show>
        </div>
        <For each={props.pick.reasons}>{(reason) => <p class="text-[11px] text-base-content/80">{reason}</p>}</For>
      </div>
      <Show when={winRate()}>
        {(wr) => (
          <span class="text-sm font-bold tabular-nums" classList={{ "text-success": wr() >= 0.5, "text-warning": wr() < 0.5 }}>
            {formatWinRate(wr())}
          </span>
        )}
      </Show>
    </div>
  );
}

function BanRow(props: { readonly ban: BanSuggestion }): JSX.Element {
  return (
    <div class="flex items-center gap-3 rounded-sm bg-base-100 px-3 py-2 ring-1 ring-line">
      <GameIcon src={championIconUrl(props.ban.championName)} label={props.ban.championName} size={34} round />
      <div class="min-w-0 flex-1">
        <span class="truncate text-sm font-semibold">{props.ban.championName}</span>
        <p class="text-[11px] text-muted">Menace : {props.ban.threatened.join(", ")}</p>
      </div>
      <span class="text-sm font-bold tabular-nums text-warning" title="Pire win rate de ton pool contre ce champion">{formatWinRate(props.ban.worstWinRate)}</span>
    </div>
  );
}

export function DraftCoachPanel(props: { readonly coach: DraftCoach | null }): JSX.Element {
  return (
    <Show
      when={props.coach}
      fallback={
        <div class="scio-panel p-4">
          <p class="text-sm text-base-content/60">Le coach de draft n'a pas encore de données pour cette sélection.</p>
        </div>
      }
    >
      {(coach) => (
        <div class="space-y-4">
          <div class="scio-panel space-y-3 p-4">
            <div class="flex flex-wrap items-center gap-2">
              <span class="scio-label">Besoins de ton équipe</span>
              <For
                each={coach().missing}
                fallback={<span class="text-[11px] text-muted">Aucun manque détecté pour l'instant.</span>}
              >
                {(need) => (
                  <span class="rounded-sm bg-accent/15 px-1.5 text-[11px] font-semibold text-accent">{need}</span>
                )}
              </For>
            </div>
            <span class="scio-label">Ton pool dans cette draft</span>
            <Show
              when={coach().pool.length > 0}
              fallback={<p class="text-sm text-base-content/60">Aucun champion de ton pool n'est disponible pour ce rôle.</p>}
            >
              <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                <For each={coach().pool}>{(pick) => <PoolRow pick={pick} />}</For>
              </div>
            </Show>
          </div>
          <Show when={coach().bans.length > 0}>
            <div class="scio-panel space-y-3 p-4">
              <span class="scio-label">Bans suggérés</span>
              <div class="grid gap-2 sm:grid-cols-3">
                <For each={coach().bans}>{(ban) => <BanRow ban={ban} />}</For>
              </div>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}
