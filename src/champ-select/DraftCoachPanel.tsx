import { For, Show, type JSX } from "solid-js";

import { formatGamesExact, formatWinRate, isLowSample, plainList } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { ChampSelectState, DraftCoach, ResolvedCounter } from "../shared/types";
import { PANEL } from "./BuildTab";

const LIST = "mt-2 divide-y divide-line";
const COUNTERS_SHOWN = 7;

function PickRow(props: { readonly name: string; readonly mark?: string | null; readonly details: readonly string[]; readonly winRate: number | null }): JSX.Element {
  return (
    <li class="flex items-center gap-3 py-2">
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={36} round />
      <div class="min-w-0 flex-1">
        <p class="truncate"><b class="font-semibold">{props.name}</b><Show when={props.mark}> <span class="text-muted">{props.mark}</span></Show></p>
        <p class="line-clamp-2 text-xs text-muted">{props.details.map((detail) => plainList(detail)).join(". ")}</p>
      </div>
      <Show when={props.winRate}>
        {(rate) => <p class="whitespace-nowrap"><b class="font-semibold">{formatWinRate(rate())}</b> <span class="text-muted">WR</span></p>}
      </Show>
    </li>
  );
}

function PoolSection(props: { readonly coach: DraftCoach | null; readonly opponent: string | null; readonly onOpenPool: () => void }): JSX.Element {
  const pool = (): DraftCoach["pool"] => props.coach?.pool ?? [];
  const title = (): string => {
    const best = pool()[0]?.championName;
    if (best === undefined) { return t("Aucun champion de ton pool n'est disponible"); }
    return props.opponent === null ? `${best} ${t("est ton meilleur choix")}` : `${best} ${t("est ton meilleur choix contre")} ${props.opponent}`;
  };
  return (
    <section>
      <h2 class="text-lg font-semibold">{title()}</h2>
      <Show
        when={pool().length > 0}
        fallback={<button type="button" class="scio-btn mt-3" onClick={() => { props.onOpenPool(); }}>{t("Configurer ton pool")}</button>}
      >
        <ul class={LIST}>
          <For each={pool()}>
            {(pick) => <PickRow name={pick.championName} mark={pick.isCurrent ? t("ton champion") : null} details={pick.reasons} winRate={pick.matchupWinRate ?? pick.baselineWinRate} />}
          </For>
        </ul>
      </Show>
    </section>
  );
}

function counterDetails(counter: ResolvedCounter): readonly string[] {
  const sample = isLowSample(counter.games) ? t("Peu de parties") : `${t("Sur")} ${formatGamesExact(counter.games)}`;
  return [sample, ...counter.reasons];
}

export function DraftPanel(props: {
  readonly coach: DraftCoach | null;
  readonly opponentName: string | null;
  readonly counters: readonly ResolvedCounter[];
  readonly cs: ChampSelectState;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const outsidePool = (): readonly ResolvedCounter[] => {
    const known = new Set([props.cs.localChampion, ...(props.coach?.pool.map((pick) => pick.championName) ?? [])]);
    return props.counters.filter((counter) => !known.has(counter.championName)).slice(0, COUNTERS_SHOWN);
  };
  const advisedBans = (): DraftCoach["bans"] => props.coach?.bans ?? [];
  return (
    <div class="grid grid-cols-2 items-start gap-3 @min-[900px]:gap-4">
      <div class={`${PANEL} space-y-6`}>
        <PoolSection coach={props.coach} opponent={props.opponentName} onOpenPool={props.onOpenPool} />
        <Show when={props.coach?.missing.length}>
          <p><span class="text-muted">{t("Il manque à ton équipe :")}</span> <b class="font-semibold">{props.coach?.missing.join(", ")}</b></p>
        </Show>
        <Show when={props.cs.bans.length > 0}>
          <section>
            <h3 class="mb-2 text-muted">{t("Déjà bannis")}</h3>
            <div class="flex flex-wrap gap-2">
              <For each={props.cs.bans}>{(ban) => <GameIcon src={championIconUrl(ban)} label={ban} size={28} round title={ban} class="opacity-60 grayscale" />}</For>
            </div>
          </section>
        </Show>
      </div>
      <Show when={outsidePool().length > 0 || advisedBans().length > 0}>
        <div class={`${PANEL} space-y-6`}>
          <Show when={outsidePool().length > 0}>
            <section>
              <h2 class="text-lg font-semibold">{t("Hors de ton pool, contre")} {props.opponentName}</h2>
              <ul class={LIST}>
                <For each={outsidePool()}>{(counter) => <PickRow name={counter.championName} details={counterDetails(counter)} winRate={counter.winRate} />}</For>
              </ul>
            </section>
          </Show>
          <Show when={advisedBans()[0]}>
            {(best) => (
              <section>
                <h2 class="text-lg font-semibold">{t("Banni,")} {best().championName} {t("protège le mieux ton pool")}</h2>
                <ul class={LIST}>
                  <For each={advisedBans()}>{(ban) => <PickRow name={ban.championName} details={[`${t("Gêne")} ${ban.threatened.join(", ")}`]} winRate={null} />}</For>
                </ul>
              </section>
            )}
          </Show>
        </div>
      </Show>
    </div>
  );
}
