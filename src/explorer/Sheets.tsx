import { createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatWinRate, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { ResolvedCounter, WinRate } from "../shared/types";

type MatchupSort = "hard" | "easy" | "games";

const closeOnEscape = (close: () => void) => (event: { readonly key: string; readonly defaultPrevented: boolean }): void => {
  if (event.key === "Escape" && !event.defaultPrevented) { close(); }
};

export function Sheet(props: { readonly title: string; readonly narrow?: boolean; readonly onClose: () => void; readonly children: () => JSX.Element }): JSX.Element {
  const opener = document.activeElement;
  let panel: HTMLElement | undefined;
  onMount(() => {
    panel?.focus();
    const onKey = closeOnEscape(() => { props.onClose(); });
    document.addEventListener("keydown", onKey);
    onCleanup(() => {
      document.removeEventListener("keydown", onKey);
      queueMicrotask(() => { if (opener instanceof HTMLElement) { opener.focus(); } });
    });
  });
  return (
    <div class="fixed inset-y-0 right-0 left-[72px] z-30 flex justify-end bg-base-100/70" onClick={(event) => { if (event.target === event.currentTarget) { props.onClose(); } }}>
      <section
        ref={(el) => { panel = el; }} role="dialog" aria-modal="true" aria-label={props.title} tabindex="-1"
        class="flex h-full flex-col border-l border-line bg-base-200 outline-none"
        classList={{ "w-[min(480px,100%)]": props.narrow, "w-[min(720px,100%)]": props.narrow !== true }}
      >
        <header class="flex items-start gap-3 pt-6" classList={{ "px-6 pb-2": props.narrow, "px-8 pb-6": props.narrow !== true }}>
          <h2 class="min-w-0 flex-1 text-title">{props.title}</h2>
          <button type="button" class="grid size-8 place-items-center rounded-sm text-muted hover:bg-base-300 hover:text-base-content" aria-label={t("Fermer")} title={t("Fermer")} onClick={() => { props.onClose(); }}>
            <Icon name="close" size={16} />
          </button>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto" classList={{ "px-6 pb-6": props.narrow, "px-8 pb-8": props.narrow !== true }}>{props.children()}</div>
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
  return `${points > 0 ? "+" : ""}${points.toFixed(1).replace(".", ",").replace("-", "−")}`;
}

function MatchupRow(props: { readonly entry: ResolvedCounter; readonly base: number; readonly mine: WinRate | null; readonly onPick: (name: string) => void }): JSX.Element {
  const gap = (): number => props.entry.winRate - props.base;
  return (
    <tr class="cursor-pointer hover:bg-base-300 [&>td:first-child]:rounded-l-sm [&>td:last-child]:rounded-r-sm" onClick={() => { props.onPick(props.entry.championName); }}>
      <td class="py-1 pr-3 pl-2">
        <button type="button" class="flex items-center gap-3 font-semibold">
          <GameIcon src={championIconUrl(props.entry.championName)} label={props.entry.championName} size={32} round />
          {props.entry.championName}
        </button>
      </td>
      <td class="pr-6 text-right font-semibold">{formatWinRate(props.entry.winRate)}</td>
      <td class={`pr-6 text-right whitespace-nowrap ${gap() >= 0 ? "text-info" : "text-error"}`}>{formatGap(gap())}</td>
      <td class="pr-6 text-right text-muted">{props.entry.games.toLocaleString("fr-FR")}</td>
      <td class="pr-4 text-right" classList={{ "text-muted": props.mine === null }}>
        <Show when={props.mine} fallback={t("pas joué")}>{(mine) => <>{formatWinRatio(mine().wins, mine().games)} {t("sur")} {mine().games}</>}</Show>
      </td>
      <td class="w-6 pr-2 text-muted"><Icon name="chevronRight" size={16} /></td>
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
    <Sheet title={`${t("Les matchups de")} ${props.champion}`} onClose={props.onClose}>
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
                <th class="pr-4 pb-2 font-normal">{t("Ton WR")}</th>
                <th />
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
