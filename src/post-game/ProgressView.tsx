import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { MatchRecord, PersonalStats, PlanStats, StatGroup, WinRate } from "../shared/memory-types";
import { ModeSwitch } from "../shared/SegmentedControl";
import { Portrait, PortraitName } from "../shell/Portrait";
import { isAram } from "./DebriefParts";
import { count, FIRST_PERCENT_GAMES, gamesOf, rate, RateChart, RateList, winsOf } from "./RateChart";
import { TooEarly } from "./TooEarly";

const OPPONENT_MIN_GAMES = 3;

const safest = (rows: readonly WinRate[]): readonly WinRate[] => rows.toSorted((a, b) => b.lowPct - a.lowPct || b.games - a.games);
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
  const known = rows.filter((row) => row.games >= OPPONENT_MIN_GAMES);
  const hardest = known.toSorted((a, b) => a.highPct - b.highPct || b.games - a.games)[0];
  if (hardest === undefined) { return null; }
  const record = `${count(hardest.wins, "victoire")} ${t("sur")} ${formatGamesCount(hardest.games)}`;
  return hardest.highPct < 50
    ? { title: `${hardest.subject} ${t("est ton adversaire le plus dur")}`, detail: `${record}.` }
    : { title: t("Aucun adversaire ne te pose de problème net"), detail: `${t("Le plus difficile pour l'instant :")} ${hardest.subject}, ${record}.` };
}

function planFact(plan: PlanStats): Fact | null {
  if (plan.followedGames === 0 || plan.ignoredGames === 0) { return null; }
  const followed = plan.followedWins / plan.followedGames;
  const ignored = plan.ignoredWins / plan.ignoredGames;
  const rates = `${formatPercent(followed)} WR ${t("quand tu suis le plan Scio")} (${formatGamesCount(plan.followedGames)}), ${formatPercent(ignored)} WR ${t("sinon")}.`;
  if (!plan.clear) { return { title: t("Impossible de dire si le plan Scio t'aide"), detail: `${rates} ${t("L'écart peut encore venir du hasard.")}` }; }
  return { title: followed > ignored ? t("Le plan Scio te réussit") : t("Tu gagnes plus sans le plan Scio"), detail: rates };
}

function mostPlayedFact(rows: readonly WinRate[], label: string): Fact | null {
  const top = rows.toSorted((a, b) => b.games - a.games)[0];
  if (top === undefined || top.games < OPPONENT_MIN_GAMES) { return null; }
  const owner = top.champion === "" ? "" : ` ${t("avec")} ${top.champion}`;
  return { title: `${top.subject}, ${t(label)}${owner}`, detail: `${count(top.wins, "victoire")} ${t("sur")} ${formatGamesCount(top.games)}.` };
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

function ChampionPortrait(props: { readonly row: WinRate }): JSX.Element {
  const record = (): string => `${count(props.row.wins, "victoire")}, ${count(props.row.games - props.row.wins, "défaite")}`;
  return (
    <Portrait champion={props.row.champion}>
      {() => (
        <>
          <PortraitName name={props.row.champion} />
          <Show
            when={props.row.games >= FIRST_PERCENT_GAMES}
            fallback={<><p class="mt-2 text-lg">{record()}</p><p class="mt-1 text-muted">{t("Ton champion le plus joué")}</p></>}
          >
            <p class="mt-2 text-lg"><b class="font-semibold">{rate(props.row)} WR</b> {t("sur")} {formatGamesCount(props.row.games)}</p>
            <p class="mt-1 text-muted">{record()}</p>
          </Show>
        </>
      )}
    </Portrait>
  );
}

function Settled(props: { readonly group: StatGroup; readonly rows: readonly WinRate[] }): JSX.Element {
  const rest = (): readonly WinRate[] => props.group.champions.filter((row) => row.games < FIRST_PERCENT_GAMES);
  const title = (): string | null => conclusion(props.rows);
  return (
    <>
      <section>
        <h2 class="max-w-[30em] text-title text-balance">{title() ?? t("Aucun champion ne se détache encore")}</h2>
        <Show
          when={title() !== null}
          fallback={<><p class="mt-2 max-w-[72ch] text-muted">{t("Aucun taux n'est assez loin de 50 % pour écarter le hasard.")}</p><RateList rows={props.rows} /></>}
        >
          <p class="mt-2 max-w-[72ch] text-muted">{t("Classés du résultat le plus sûr au moins sûr : le taux et le nombre de parties comptent tous les deux.")}</p>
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

export function ProgressView(props: { readonly stats: PersonalStats; readonly matches: readonly MatchRecord[]; readonly onOpenDebrief: (matchId: number) => void }): JSX.Element {
  const [picked, setPicked] = createSignal<boolean | null>(null);
  const aram = (): boolean => picked() ?? gamesOf(props.stats.aram.champions) > gamesOf(props.stats.rift.champions);
  const group = (): StatGroup => (aram() ? props.stats.aram : props.stats.rift);
  const games = (): number => gamesOf(group().champions);
  const rows = (): readonly WinRate[] => safest(group().champions.filter((row) => row.games >= FIRST_PERCENT_GAMES));
  const face = (): WinRate | undefined => rows()[0] ?? group().champions[0];
  return (
    <div class="@container space-y-12">
      <Show when={face()}>{(row) => <ChampionPortrait row={row()} />}</Show>
      <div class="space-y-6">
        <div class="flex min-h-9 items-center justify-between gap-4 pt-2">
          <p class="text-lg">
            <Show when={rows().length > 0} fallback={games() === 0 ? t("Aucune partie enregistrée dans ce mode") : ""}>
              {formatPercent(winsOf(group().champions) / games())} WR {t("sur")} {formatGamesCount(games())}
            </Show>
          </p>
          <ModeSwitch aram={aram()} onChange={(next) => { setPicked(next); }} />
        </div>
        <div class="space-y-12">
          <Show
            when={rows().length > 0}
            fallback={<Show when={games() > 0}><TooEarly group={group()} matches={props.matches.filter((match) => isAram(match) === aram())} onOpenDebrief={props.onOpenDebrief} /></Show>}
          >
            <Settled group={group()} rows={rows()} />
          </Show>
        </div>
      </div>
    </div>
  );
}
