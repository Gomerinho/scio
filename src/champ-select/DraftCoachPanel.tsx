import { For, Show, type JSX } from "solid-js";

import { isLowSample } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { ChampSelectState, DraftCoach, ResolvedCounter } from "../shared/types";
import { PickRow } from "./BenchPanel";

const LIST = "mt-6 grid gap-x-12 gap-y-6 @min-[700px]:grid-cols-2";
const COUNTERS_SHOWN = 8;

function PoolSection(props: { readonly coach: DraftCoach | null; readonly opponent: string | null; readonly onOpenPool: () => void }): JSX.Element {
  const pool = (): DraftCoach["pool"] => props.coach?.pool ?? [];
  const title = (): string => {
    const best = pool()[0]?.championName;
    if (best === undefined) { return t("Aucun champion de ton pool n'est disponible"); }
    return props.opponent === null ? `${best} ${t("est ton meilleur choix")}` : `${best} ${t("est ton meilleur choix contre")} ${props.opponent}`;
  };
  return (
    <section>
      <h2 class="text-title">{title()}</h2>
      <Show
        when={pool().length > 0}
        fallback={<button type="button" class="btn mt-4" onClick={() => { props.onOpenPool(); }}>{t("Configurer ton pool")}</button>}
      >
        <p class="mt-2 text-muted">{props.opponent === null ? t("Clique un adversaire en haut pour voir les picks contre lui.") : t("Les champions de ton pool, du plus au moins adapté.")}</p>
        <ul class={LIST}>
          <For each={pool()}>
            {(pick) => <PickRow name={pick.championName} mark={pick.isCurrent ? t("ton champion") : null} details={pick.reasons} winRate={pick.matchupWinRate ?? pick.baselineWinRate} />}
          </For>
        </ul>
      </Show>
    </section>
  );
}

function Counters(props: { readonly counters: readonly ResolvedCounter[] }): JSX.Element {
  return (
    <Show when={props.counters.length > 0}>
      <section>
        <h2 class="text-lg font-semibold">{props.counters[0]?.championName} {t("est le meilleur choix hors de ton pool")}</h2>
        <ul class={LIST}>
          <For each={props.counters.slice(0, COUNTERS_SHOWN)}>
            {(counter) => (
              <PickRow name={counter.championName} mark={null} details={isLowSample(counter.games) ? [t("Peu de parties, à prendre avec prudence")] : []} winRate={counter.winRate} games={counter.games} />
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}

function Bans(props: { readonly coach: DraftCoach | null; readonly bans: readonly string[] }): JSX.Element {
  const advised = (): DraftCoach["bans"] => props.coach?.bans ?? [];
  return (
    <Show when={advised().length > 0 || props.bans.length > 0}>
      <section>
        <h2 class="text-lg font-semibold">{advised()[0] === undefined ? t("Bans") : `${t("Banni,")} ${advised()[0]?.championName ?? ""} ${t("protège le mieux ton pool")}`}</h2>
        <Show when={advised().length > 0}>
          <p class="mt-1 text-muted">{t("Le WR est celui de ton champion le plus gêné par lui.")}</p>
          <ul class={LIST}>
            <For each={advised()}>{(ban) => <PickRow name={ban.championName} mark={null} details={[`${t("Gêne")} ${ban.threatened.join(", ")}`]} winRate={ban.worstWinRate} />}</For>
          </ul>
        </Show>
        <Show when={props.bans.length > 0}>
          <div class="mt-6 flex flex-wrap items-center gap-2">
            <span class="mr-1 text-muted">{t("Déjà bannis")}</span>
            <For each={props.bans}>{(ban) => <GameIcon src={championIconUrl(ban)} label={ban} size={24} round title={ban} class="opacity-50 grayscale" />}</For>
          </div>
        </Show>
      </section>
    </Show>
  );
}

export function DraftPanel(props: {
  readonly coach: DraftCoach | null;
  readonly opponentName: string | null;
  readonly counters: readonly ResolvedCounter[];
  readonly cs: ChampSelectState;
  readonly onOpenPool: () => void;
}): JSX.Element {
  const metaCounters = (): readonly ResolvedCounter[] => {
    const known = new Set([props.cs.localChampion, ...(props.coach?.pool.map((pick) => pick.championName) ?? [])]);
    return props.counters.filter((counter) => !known.has(counter.championName));
  };
  return (
    <div class="@container space-y-12">
      <PoolSection coach={props.coach} opponent={props.opponentName} onOpenPool={props.onOpenPool} />
      <Show when={props.coach?.missing.length}>
        <p class="text-lg"><span class="text-muted">{t("Il manque à ton équipe :")}</span> {props.coach?.missing.join(", ")}</p>
      </Show>
      <Counters counters={metaCounters()} />
      <Bans coach={props.coach} bans={props.cs.bans} />
    </div>
  );
}
