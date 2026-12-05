import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGamesCount } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { PersonalStats, StatGroup, WinRate } from "../shared/memory-types";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";

const MAX_ROWS = 8;

type StatMode = "rift" | "aram";

interface StatList {
  readonly title: string;
  readonly rows: readonly WinRate[];
  readonly portraits: (row: WinRate) => readonly string[];
  readonly label: (row: WinRate) => JSX.Element;
}

const MODES: readonly Segment<StatMode>[] = [{ id: "rift", label: "Faille" }, { id: "aram", label: "ARAM" }];

function percent(wins: number, games: number): string {
  return games > 0 ? String(Math.round((wins / games) * 100)) : "—";
}

function statLists(group: StatGroup): readonly StatList[] {
  const lists: readonly StatList[] = [
    { title: t("Champions"), rows: group.champions, portraits: (row) => [row.champion], label: (row) => row.champion },
    {
      title: t("Matchups"),
      rows: group.matchups,
      portraits: (row) => [row.champion, row.subject],
      label: (row) => <>{row.champion} <span class="text-muted">{t("contre")}</span> {row.subject}</>,
    },
    { title: t("Pages"), rows: group.pages, portraits: () => [], label: (row) => [row.champion, row.subject].filter((p) => p !== "").join(" · ") },
    { title: t("Augments"), rows: group.augments, portraits: () => [], label: (row) => [row.champion, row.subject].filter((p) => p !== "").join(" · ") },
  ];
  return lists.filter((list) => list.rows.length > 0);
}

function Figure(props: { readonly label: string; readonly wins: number; readonly games: number; readonly note: string; readonly dim?: boolean }): JSX.Element {
  return (
    <div class="min-w-0 border-line py-4 pr-4 [&:not(:first-child)]:border-l [&:not(:first-child)]:pl-5">
      <p class="scio-label">{props.label}</p>
      <p class="mt-1.5 font-display text-[30px] leading-none font-bold tabular-nums" classList={{ "text-muted": props.dim === true }}>
        {percent(props.wins, props.games)}
        <span class="ml-1 font-sans text-[22px] font-normal">%</span>
      </p>
      <p class="mt-2 truncate text-xs tabular-nums text-muted">{props.note}</p>
    </div>
  );
}

function StatRow(props: { readonly list: StatList; readonly row: WinRate }): JSX.Element {
  const ratio = (): number => (props.row.games > 0 ? props.row.wins / props.row.games : 0);
  return (
    <li class="flex h-9 items-center gap-3 text-[13px]">
      <span class="flex shrink-0 -space-x-1.5">
        <For each={props.list.portraits(props.row)} fallback={<span class="h-6 w-6 rounded-md bg-base-300" />}>
          {(name) => <GameIcon src={championIconUrl(name)} label={name} size={24} round class="ring-2 ring-base-100" />}
        </For>
      </span>
      <span class="min-w-0 flex-1 truncate">{props.list.label(props.row)}</span>
      <span class="h-1 w-16 shrink-0 rounded-full bg-base-300 max-[999px]:hidden">
        <span class="block h-full rounded-full bg-base-content/80" style={{ width: `${String(Math.round(ratio() * 100))}%` }} />
      </span>
      <span class="w-12 text-right font-semibold tabular-nums">{percent(props.row.wins, props.row.games)}&nbsp;%</span>
      <span class="w-16 text-right text-xs tabular-nums text-muted">{formatGamesCount(props.row.games)}</span>
    </li>
  );
}

export function PersonalStatsPanel(props: { readonly stats: PersonalStats }): JSX.Element {
  const [mode, setMode] = createSignal<StatMode>("rift");
  const group = (): StatGroup => props.stats[mode()];
  const games = (): number => group().champions.reduce((total, row) => total + row.games, 0);
  const wins = (): number => group().champions.reduce((total, row) => total + row.wins, 0);
  const plan = (): StatGroup["plan"] => group().plan;
  const judged = (): number => plan().followedGames + plan().ignoredGames;
  const lists = (): readonly StatList[] => statLists(group());

  return (
    <section>
      <div class="flex items-center gap-3 border-b border-line pb-3">
        <h2 class="scio-label">
          {t("Tes")} {games()} {t("dernières parties en")} {mode() === "rift" ? t("Faille") : "ARAM"}
        </h2>
        <span class="flex-1" />
        <SegmentedControl ariaLabel={t("Mode")} segments={MODES} value={mode()} dense onChange={(next) => { setMode(next); }} />
      </div>
      <Show
        when={games() > 0}
        fallback={<p class="py-6 text-sm text-muted">{t("Pas encore de parties enregistrées dans ce mode.")}</p>}
      >
        <div class="grid grid-cols-4 border-b border-line">
          <Figure label={t("Victoires")} wins={wins()} games={games()} note={`${String(wins())} ${t("sur")} ${formatGamesCount(games())}`} />
          <Figure label={t("Plan Scio suivi")} wins={plan().followedWins} games={plan().followedGames} note={`${t("de victoires")} · ${formatGamesCount(plan().followedGames)}`} />
          <Figure label={t("Plan ignoré")} wins={plan().ignoredWins} games={plan().ignoredGames} note={`${t("de victoires")} · ${formatGamesCount(plan().ignoredGames)}`} dim />
          <Figure label={t("Taux de suivi")} wins={plan().followedGames} games={judged()} note={t("des parties jugées")} />
        </div>
        <div class="grid gap-x-10 gap-y-6 pt-5 lg:grid-cols-2">
          <For each={lists()}>
            {(list) => (
              <div class="min-w-0">
                <h3 class="scio-label mb-1.5">{list.title}</h3>
                <ul>
                  <For each={list.rows.slice(0, MAX_ROWS)}>{(row) => <StatRow list={list} row={row} />}</For>
                </ul>
              </div>
            )}
          </For>
        </div>
      </Show>
    </section>
  );
}
