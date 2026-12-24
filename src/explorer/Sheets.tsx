import { createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatGamesExact, formatWinRate, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import { SegmentedControl } from "../shared/SegmentedControl";
import { Triangle } from "../shared/Triangle";
import type { ResolvedCounter, WinRate } from "../shared/types";

type MatchupSort = "hard" | "easy" | "games";

const closeOnEscape = (close: () => void) => (event: { readonly key: string }): void => {
  if (event.key === "Escape") { close(); }
};

export function Sheet(props: { readonly title: string; readonly subtitle: string; readonly onClose: () => void; readonly children: () => JSX.Element }): JSX.Element {
  onMount(() => {
    const onKey = closeOnEscape(() => { props.onClose(); });
    document.addEventListener("keydown", onKey);
    onCleanup(() => { document.removeEventListener("keydown", onKey); });
  });
  return (
    <div class="fixed inset-y-0 right-0 left-[72px] z-30 flex justify-end bg-base-100/70" onClick={(event) => { if (event.target === event.currentTarget) { props.onClose(); } }}>
      <section role="dialog" aria-modal="true" aria-label={props.title} class="flex h-full w-[min(720px,100%)] flex-col bg-base-200">
        <header class="flex items-start gap-3 px-8 pt-8 pb-6">
          <div class="min-w-0 flex-1">
            <h2 class="text-title">{props.title}</h2>
            <p class="mt-1 text-muted">{props.subtitle}</p>
          </div>
          <button type="button" class="grid size-8 place-items-center rounded-sm text-muted hover:bg-base-300 hover:text-base-content" aria-label={t("Fermer")} title={t("Fermer")} onClick={() => { props.onClose(); }}>
            <Icon name="close" size={16} />
          </button>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">{props.children()}</div>
      </section>
    </div>
  );
}

function sortMatchups(rows: readonly ResolvedCounter[], sort: MatchupSort): readonly ResolvedCounter[] {
  if (sort === "games") { return rows.toSorted((a, b) => b.games - a.games); }
  const sorted = rows.toSorted((a, b) => a.winRate - b.winRate);
  return sort === "hard" ? sorted : sorted.toReversed();
}

function formatGap(gap: number): string {
  const points = Math.round(gap * 1000) / 10;
  return `${points > 0 ? "+" : ""}${points.toFixed(1).replace(".", ",")}`;
}

function MatchupRow(props: { readonly entry: ResolvedCounter; readonly base: number; readonly mine: WinRate | null; readonly onPick: (name: string) => void }): JSX.Element {
  const gap = (): number => props.entry.winRate - props.base;
  return (
    <tr class="cursor-pointer hover:bg-base-300 [&>td:first-child]:rounded-l-sm [&>td:last-child]:rounded-r-sm" onClick={() => { props.onPick(props.entry.championName); }}>
      <td class="py-1 pr-3 pl-2">
        <span class="flex items-center gap-3 font-semibold">
          <GameIcon src={championIconUrl(props.entry.championName)} label={props.entry.championName} size={32} round />
          {props.entry.championName}
        </span>
      </td>
      <td class="pr-6 text-right font-semibold">{formatWinRate(props.entry.winRate)}</td>
      <td class="pr-6 text-right whitespace-nowrap"><Triangle up={gap() >= 0} class={gap() >= 0 ? "text-info" : "text-error"} /> {formatGap(gap())}</td>
      <td class="pr-6 text-right text-muted">{formatGamesExact(props.entry.games)}</td>
      <td class="pr-2 text-right" classList={{ "text-muted": props.mine === null }}>
        <Show when={props.mine} fallback={t("pas joué")}>{(mine) => <>{formatWinRatio(mine().wins, mine().games)} {t("sur")} {formatGamesExact(mine().games)}</>}</Show>
      </td>
    </tr>
  );
}

export function MatchupsSheet(props: {
  readonly champion: string;
  readonly matchups: readonly ResolvedCounter[];
  readonly base: number;
  readonly personal: readonly WinRate[];
  readonly onPick: (name: string) => void;
  readonly onClose: () => void;
}): JSX.Element {
  const [filter, setFilter] = createSignal("");
  const [sort, setSort] = createSignal<MatchupSort>("hard");
  const rows = (): readonly ResolvedCounter[] => {
    const needle = filter().trim().toLowerCase();
    return sortMatchups(props.matchups.filter((entry) => entry.championName.toLowerCase().includes(needle)), sort());
  };
  return (
    <Sheet title={`${t("Les matchups de")} ${props.champion}`} subtitle={`${String(props.matchups.length)} ${t("adversaires classés. Clique une ligne pour voir le build contre lui.")}`} onClose={props.onClose}>
      {() => (
        <>
          <div class="mb-6 flex items-center gap-3">
            <input
              type="text" value={filter()} placeholder={t("Filtrer")} aria-label={t("Filtrer les matchups")}
              class="h-9 w-56 rounded-sm bg-base-300 px-3 placeholder:text-muted"
              onInput={(event) => { setFilter(event.currentTarget.value); }}
            />
            <SegmentedControl
              ariaLabel={t("Trier")} value={sort()}
              segments={[{ id: "hard", label: t("Le contrent") }, { id: "easy", label: t("Il domine") }, { id: "games", label: t("Parties") }]}
              onChange={(next) => { setSort(next); }}
            />
          </div>
          <table class="w-full">
            <thead>
              <tr class="text-right text-xs text-muted">
                <th class="pb-2 pl-2 text-left font-normal">{t("Adversaire")}</th>
                <th class="pr-6 pb-2 font-normal">WR</th>
                <th class="pr-6 pb-2 font-normal">{t("Écart au WR moyen")}</th>
                <th class="pr-6 pb-2 font-normal">{t("Parties")}</th>
                <th class="pr-2 pb-2 font-normal">{t("Ton WR")}</th>
              </tr>
            </thead>
            <tbody>
              <For each={rows()}>
                {(entry) => <MatchupRow entry={entry} base={props.base} mine={findWinRate(props.personal, props.champion, entry.championName)} onPick={props.onPick} />}
              </For>
            </tbody>
          </table>
          <Show when={rows().length === 0}><p class="py-6 text-muted">{t("Aucun matchup ne correspond.")}</p></Show>
        </>
      )}
    </Sheet>
  );
}
