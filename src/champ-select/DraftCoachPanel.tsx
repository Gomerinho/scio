import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { BanSuggestion, DraftCoach, PoolPick } from "../shared/types";
import { tileClass } from "./tile";

function PoolRow(props: { readonly pick: PoolPick }): JSX.Element {
  const winRate = (): number | null => props.pick.matchupWinRate ?? props.pick.baselineWinRate;
  return (
    <div class={`flex items-start gap-3 ${tileClass(props.pick.isCurrent)}`}>
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={38} round />
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="flex items-baseline gap-1.5">
          <span class="truncate text-sm font-semibold">{props.pick.championName}</span>
          <Show when={props.pick.isCurrent}>
            <span class="scio-label">{t("Actuel")}</span>
          </Show>
        </div>
        <For each={props.pick.reasons}>{(reason) => <p class="text-[11px] text-base-content/70">{reason}</p>}</For>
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
    <div class={`flex items-center gap-3 ${tileClass(false)}`}>
      <GameIcon src={championIconUrl(props.ban.championName)} label={props.ban.championName} size={38} round />
      <div class="min-w-0 flex-1">
        <span class="truncate text-sm font-semibold">{props.ban.championName}</span>
        <p class="truncate text-[11px] text-muted">{t("Menace :")} {props.ban.threatened.join(" · ")}</p>
      </div>
      <span class="text-sm font-bold tabular-nums text-warning" title={t("Pire win rate de ton pool contre ce champion")}>{formatWinRate(props.ban.worstWinRate)}</span>
    </div>
  );
}

export function DraftCoachPanel(props: { readonly coach: DraftCoach | null }): JSX.Element {
  return (
    <Show
      when={props.coach}
      fallback={
        <div class="scio-panel p-4">
          <p class="text-sm text-base-content/70">{t("Le coach de draft n'a pas encore de données pour cette sélection.")}</p>
        </div>
      }
    >
      {(coach) => (
        <div class="space-y-3.5">
          <div class="scio-panel space-y-3 p-4">
            <div class="flex flex-wrap items-center gap-2">
              <span class="scio-label">{t("Besoins de ton équipe")}</span>
              <For
                each={coach().missing}
                fallback={<span class="text-xs text-muted">{t("Aucun manque détecté pour l'instant.")}</span>}
              >
                {(need) => (
                  <span class="rounded-full border border-frame bg-base-200 px-2 text-xs font-semibold">{need}</span>
                )}
              </For>
            </div>
            <span class="scio-label">{t("Ton pool dans cette draft")}</span>
            <Show
              when={coach().pool.length > 0}
              fallback={<p class="text-sm text-base-content/70">{t("Aucun champion de ton pool n'est disponible pour ce rôle.")}</p>}
            >
              <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                <For each={coach().pool}>{(pick) => <PoolRow pick={pick} />}</For>
              </div>
            </Show>
          </div>
          <Show when={coach().bans.length > 0}>
            <div class="scio-panel space-y-3 p-4">
              <span class="scio-label">{t("Bans suggérés")}</span>
              <div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                <For each={coach().bans}>{(ban) => <BanRow ban={ban} />}</For>
              </div>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}
