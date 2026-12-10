import { Show, type JSX } from "solid-js";

import { formatGameTime, formatModeLabel, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { ProfileGame } from "../shared/memory-types";
import { formatKda, OUTCOME_LABELS, OUTCOME_TONES } from "./DebriefParts";
import { dayLabel, hourOf } from "./MatchList";

export function GamesSummary(props: { readonly games: readonly ProfileGame[] }): JSX.Element {
  const wins = (): number => props.games.filter((game) => game.outcome === "win").length;
  const losses = (): number => props.games.filter((game) => game.outcome === "loss").length;
  const kda = (): string => {
    const total = props.games.reduce((sum, game) => ({ ka: sum.ka + game.kills + game.assists, d: sum.d + game.deaths }), { ka: 0, d: 0 });
    return (total.ka / Math.max(total.d, 1)).toFixed(1).replace(".", ",");
  };
  return (
    <span class="text-[13px] tabular-nums">
      <b class="text-success">{String(wins())} V</b> · <b class="text-error">{String(losses())} D</b>
      <Show when={wins() + losses() > 0}> · {formatWinRate(wins() / (wins() + losses()))} WR</Show> · KDA {kda()}
    </span>
  );
}

export function GameRow(props: { readonly game: ProfileGame; readonly debriefId: number | null; readonly onOpen: (matchId: number) => void }): JSX.Element {
  const champion = (): string => props.game.champion === "" ? t("Champion inconnu") : props.game.champion;
  const body = (): JSX.Element => (
    <>
      <GameIcon src={championIconUrl(props.game.champion)} label={champion()} size={34} round />
      <span class="min-w-0 flex-1">
        <span class="flex items-center gap-2 truncate text-[13px] font-semibold">
          {champion()}
          <Show when={props.debriefId !== null}>
            <span class="rounded-md border border-frame px-1.5 text-[11px] font-medium">{t("débrief")}</span>
          </Show>
        </span>
        <span class="block truncate text-[11.5px] tabular-nums text-muted">
          {formatModeLabel(props.game.mode)} · {dayLabel(props.game.endedAtMs, new Date())} {hourOf(props.game.endedAtMs)} · {formatGameTime(props.game.durationSec)}
        </span>
      </span>
      <span class="shrink-0 text-right">
        <span class="block text-[12.5px] font-semibold tabular-nums">{formatKda(props.game)}</span>
        <span class={`block text-[11.5px] font-semibold ${OUTCOME_TONES[props.game.outcome]}`}>{t(OUTCOME_LABELS[props.game.outcome])}</span>
      </span>
    </>
  );
  return (
    <Show when={props.debriefId} fallback={<div class="flex items-center gap-2.5 px-2.5 py-2">{body()}</div>}>
      {(matchId) => (
        <button
          type="button"
          title={t("Ouvrir le débrief")}
          class="flex w-full items-center gap-2.5 rounded-[10px] px-2.5 py-2 text-left transition-colors hover:bg-base-200"
          onClick={() => { props.onOpen(matchId()); }}
        >
          {body()}
        </button>
      )}
    </Show>
  );
}
