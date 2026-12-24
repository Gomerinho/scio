import { Show, type JSX } from "solid-js";

import { formatModeLabel, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { ProfileGame } from "../shared/memory-types";
import { formatKda, OutcomeWord } from "./DebriefParts";
import { dayLabel, hourOf } from "./MatchList";

export function GamesSummary(props: { readonly games: readonly ProfileGame[] }): JSX.Element {
  const wins = (): number => props.games.filter((game) => game.outcome === "win").length;
  const losses = (): number => props.games.filter((game) => game.outcome === "loss").length;
  const kda = (): string => {
    const total = props.games.reduce((sum, game) => ({ ka: sum.ka + game.kills + game.assists, d: sum.d + game.deaths }), { ka: 0, d: 0 });
    return (total.ka / Math.max(total.d, 1)).toFixed(1).replace(".", ",");
  };
  return (
    <>
      <h2 class="text-title">{wins()} {wins() > 1 ? t("victoires") : t("victoire")} {t("sur ses")} {props.games.length} {t("dernières parties")}</h2>
      <p class="mt-2 text-muted">{formatWinRate(wins() / Math.max(1, wins() + losses()))} WR, KDA {t("moyen")} {kda()}</p>
    </>
  );
}

export function GameRow(props: { readonly game: ProfileGame; readonly debriefId: number | null; readonly onOpen: (matchId: number) => void }): JSX.Element {
  const champion = (): string => props.game.champion === "" ? t("Champion inconnu") : props.game.champion;
  return (
    <li>
      <button
        type="button" disabled={props.debriefId === null} title={props.debriefId === null ? undefined : t("Ouvrir le débrief")}
        class="-mx-2 grid w-[calc(100%+16px)] grid-cols-[44px_minmax(0,1fr)_96px_72px_104px] items-center gap-4 rounded-sm px-2 py-2 text-left enabled:hover:bg-panel disabled:cursor-default"
        onClick={() => { if (props.debriefId !== null) { props.onOpen(props.debriefId); } }}
      >
        <GameIcon src={championIconUrl(props.game.champion)} label={champion()} size={44} round />
        <span class="min-w-0">
          <span class="block truncate font-semibold">{champion()}</span>
          <span class="block truncate text-xs text-muted">
            {formatModeLabel(props.game.mode)}<Show when={props.debriefId !== null}>, <span class="text-base-content">{t("débrief disponible")}</span></Show>
          </span>
        </span>
        <OutcomeWord outcome={props.game.outcome} />
        <span class="text-right">{formatKda(props.game)}</span>
        <span class="text-right text-muted">
          <span class="block">{dayLabel(props.game.endedAtMs, new Date())}</span>
          <span class="block text-xs">{hourOf(props.game.endedAtMs)}, {Math.round(props.game.durationSec / 60)} min</span>
        </span>
      </button>
    </li>
  );
}
