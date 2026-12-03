import { createSignal, For, Show, type JSX } from "solid-js";

import { PanelHeader } from "../in-game/Panel";
import { formatGamesCount, formatWinRatio } from "../shared/format";
import { t } from "../shared/i18n";
import type { PersonalStats, PlanStats, StatGroup, WinRate } from "../shared/memory-types";

const MAX_ROWS = 8;

type StatMode = "rift" | "aram";

interface StatList {
  readonly title: string;
  readonly rows: readonly WinRate[];
  readonly label: (row: WinRate) => string;
}

function joined(row: WinRate): string {
  return [row.champion, row.subject].filter((part) => part.length > 0).join(" · ");
}

function planRows(plan: PlanStats): readonly WinRate[] {
  const total = plan.followedGames + plan.ignoredGames;
  if (total === 0) {
    return [];
  }
  return [
    { champion: "", subject: t("Taux de suivi"), wins: plan.followedGames, games: total },
    { champion: "", subject: t("Plan suivi"), wins: plan.followedWins, games: plan.followedGames },
    { champion: "", subject: t("Plan ignoré"), wins: plan.ignoredWins, games: plan.ignoredGames },
  ];
}

function statLists(group: StatGroup): readonly StatList[] {
  const lists: readonly StatList[] = [
    { title: t("Suivi du plan Scio"), rows: planRows(group.plan), label: (row) => row.subject },
    { title: "Champions", rows: group.champions, label: (row) => row.champion },
    { title: "Matchups", rows: group.matchups, label: (row) => `${row.champion} vs ${row.subject}` },
    { title: "Pages", rows: group.pages, label: joined },
    { title: "Augments", rows: group.augments, label: joined },
  ];
  return lists.filter((list) => list.rows.length > 0);
}

function topRows(rows: readonly WinRate[]): readonly WinRate[] {
  return rows.slice(0, MAX_ROWS);
}

function StatListView(props: { readonly list: StatList }): JSX.Element {
  return (
    <section class="space-y-1.5">
      <h3 class="scio-label">{props.list.title}</h3>
      <ul class="space-y-1 text-sm">
        <For each={topRows(props.list.rows)}>
          {(row) => (
            <li class="flex items-baseline gap-2">
              <span class="min-w-0 flex-1 truncate">{props.list.label(row)}</span>
              <span class="font-semibold tabular-nums">{formatWinRatio(row.wins, row.games)}</span>
              <span class="w-20 text-right text-xs text-muted tabular-nums">{formatGamesCount(row.games)}</span>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

function ModeToggle(props: { readonly mode: StatMode; readonly onSelect: (mode: StatMode) => void }): JSX.Element {
  return (
    <div class="flex gap-1">
      <For each={[["rift", "Faille"], ["aram", "ARAM"]] as const}>
        {([id, label]) => (
          <button
            type="button"
            class="h-7 rounded-full px-3 text-xs font-semibold transition-colors"
            classList={{
              "bg-base-300 text-base-content ring-1 ring-frame ring-inset": props.mode === id,
              "text-base-content/70 hover:text-base-content": props.mode !== id,
            }}
            onClick={() => { props.onSelect(id); }}
          >
            {label}
          </button>
        )}
      </For>
    </div>
  );
}

export function PersonalStatsPanel(props: { readonly stats: PersonalStats; readonly single?: boolean }): JSX.Element {
  const [mode, setMode] = createSignal<StatMode>("rift");
  const lists = (): readonly StatList[] => statLists(props.stats[mode()]);

  return (
    <div class="scio-panel">
      <PanelHeader title="Tes stats perso" aside={() => <ModeToggle mode={mode()} onSelect={(next) => { setMode(next); }} />} />
      <Show
        when={lists().length > 0}
        fallback={<p class="px-4 py-4 text-sm text-muted">Pas encore de parties enregistrées dans ce mode.</p>}
      >
        <div class="grid gap-x-6 gap-y-4 p-4" classList={{ "md:grid-cols-2": props.single !== true }}>
          <For each={lists()}>{(list) => <StatListView list={list} />}</For>
        </div>
      </Show>
    </div>
  );
}
