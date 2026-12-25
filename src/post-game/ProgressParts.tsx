import { For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { PlanStats, StatGroup, WinRate } from "../shared/memory-types";
import { Portrait, PortraitName } from "../shell/Portrait";
import { count, FIRST_PERCENT_GAMES, gamesOf, rate, RateChart, RateList, winsOf } from "./RateChart";

const OPPONENT_MIN_GAMES = 3;

const names = (rows: readonly WinRate[]): string => rows.map((row) => row.champion).join(rows.length > 2 ? ", " : ` ${t("et")} `);

function conclusion(rows: readonly WinRate[]): string | null {
  const winners = rows.filter((row) => row.lowPct > 50);
  const losers = rows.filter((row) => row.highPct < 50);
  const only = winners[0];
  if (only !== undefined && winners.length === 1) { return `${only.champion} ${t("est le seul champion avec lequel tu gagnes nettement plus d'une partie sur deux")}`; }
  if (winners.length > 1) { return `${t("Tu gagnes nettement plus d'une partie sur deux avec")} ${names(winners)}`; }
  return losers.length > 0 ? `${t("Tu perds nettement plus d'une partie sur deux avec")} ${names(losers)}` : null;
}

interface Fact { readonly title: string; readonly detail: string }

function opponentFact(rows: readonly WinRate[]): Fact | null {
  const losing = rows.filter((row) => row.games >= OPPONENT_MIN_GAMES && row.highPct < 50);
  const hardest = losing.toSorted((a, b) => a.highPct - b.highPct || b.games - a.games)[0];
  if (hardest === undefined) { return null; }
  return { title: `${hardest.subject} ${t("est ton adversaire le plus dur")}`, detail: `${count(hardest.wins, "victoire")} ${t("sur")} ${formatGamesCount(hardest.games)}` };
}

function planFact(plan: PlanStats): Fact | null {
  if (plan.followedGames === 0 || plan.ignoredGames === 0) { return null; }
  const followed = plan.followedWins / plan.followedGames;
  const ignored = plan.ignoredWins / plan.ignoredGames;
  const rates = `${formatPercent(followed)} WR ${t("avec le plan Scio")}, ${formatPercent(ignored)} WR ${t("sans")}`;
  if (!plan.clear) { return { title: rates, detail: `${formatGamesCount(plan.followedGames)} ${t("et")} ${formatGamesCount(plan.ignoredGames)}, ${t("trop peu pour conclure")}` }; }
  return { title: followed > ignored ? t("Le plan Scio te réussit") : t("Tu gagnes plus sans le plan Scio"), detail: rates };
}

function mostPlayedFact(rows: readonly WinRate[], label: string): Fact | null {
  const top = rows.toSorted((a, b) => b.games - a.games)[0];
  if (top === undefined || top.games < OPPONENT_MIN_GAMES) { return null; }
  const owner = top.champion === "" ? "" : ` ${t("avec")} ${top.champion}`;
  return { title: `${top.subject}, ${t(label)}${owner}`, detail: `${count(top.wins, "victoire")} ${t("sur")} ${formatGamesCount(top.games)}` };
}

function Facts(props: { readonly group: StatGroup }): JSX.Element {
  const facts = (): readonly Fact[] =>
    [
      opponentFact(props.group.opponents), planFact(props.group.plan),
      mostPlayedFact(props.group.pages, "ta page la plus jouée"), mostPlayedFact(props.group.augments, "ton augment le plus pris"),
    ].filter((fact) => fact !== null);
  return (
    <section class="grid gap-x-12 gap-y-8 @xl:grid-cols-2">
      <For each={facts()}>{(fact) => <div><h2 class="text-lg font-semibold text-balance">{fact.title}</h2><p class="mt-2 text-muted">{fact.detail}</p></div>}</For>
    </section>
  );
}

export function ChampionPortrait(props: { readonly row: WinRate }): JSX.Element {
  return (
    <Portrait champion={props.row.champion}>
      {() => (
        <>
          <PortraitName name={props.row.champion} />
          <Show
            when={props.row.games >= FIRST_PERCENT_GAMES}
            fallback={<p class="mt-2 text-lg">{count(props.row.wins, "victoire")}, {count(props.row.games - props.row.wins, "défaite")}</p>}
          >
            <p class="mt-2 text-lg tabular-nums"><b class="font-semibold">{rate(props.row)} WR</b> {t("sur")} {formatGamesCount(props.row.games)}</p>
          </Show>
        </>
      )}
    </Portrait>
  );
}

export function Settled(props: { readonly group: StatGroup; readonly rows: readonly WinRate[] }): JSX.Element {
  const rest = (): readonly WinRate[] => props.group.champions.filter((row) => row.games < FIRST_PERCENT_GAMES);
  const title = (): string | null => conclusion(props.rows);
  return (
    <>
      <section>
        <h2 class="max-w-[30em] text-title text-balance">{title() ?? t("Aucun champion ne se détache encore")}</h2>
        <Show when={title() !== null} fallback={<RateList rows={props.rows} />}>
          <RateChart rows={props.rows} />
        </Show>
        <Show when={rest().length > 0}>
          <p class="mt-4 text-muted">
            {count(rest().length, "autre champion").replace("autre champions", "autres champions")} {t("joués moins de 5 fois chacun :")} {count(winsOf(rest()), "victoire")} {t("sur")} {formatGamesCount(gamesOf(rest()))}.
          </p>
        </Show>
      </section>
      <Facts group={props.group} />
    </>
  );
}
