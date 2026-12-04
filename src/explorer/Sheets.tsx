import { createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatGamesExact, formatWinRate, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import type { WinRate } from "../shared/memory-types";
import type { ResolvedCounter } from "../shared/meta-types";
import { SegmentedControl } from "../shared/SegmentedControl";

type MatchupSort = "hard" | "easy" | "games";

interface KeyPress {
  readonly key: string;
}

function closeOnEscape(close: () => void): (event: KeyPress) => void {
  return (event) => {
    if (event.key === "Escape") {
      close();
    }
  };
}

export function Sheet(props: {
  readonly title: string;
  readonly subtitle: string;
  readonly onClose: () => void;
  readonly children: () => JSX.Element;
}): JSX.Element {
  onMount(() => {
    const onKey = closeOnEscape(() => { props.onClose(); });
    document.addEventListener("keydown", onKey);
    onCleanup(() => { document.removeEventListener("keydown", onKey); });
  });
  return (
    <div class="fixed inset-y-0 right-0 left-[72px] z-30 flex justify-end bg-base-100/55" onClick={(event) => { if (event.target === event.currentTarget) { props.onClose(); } }}>
      <section role="dialog" aria-modal="true" aria-label={props.title} class="flex h-full w-[min(720px,100%)] flex-col border-l border-frame bg-base-200">
        <header class="flex items-start gap-3 border-b border-line px-6 pt-5 pb-4">
          <div class="min-w-0 flex-1">
            <h2 class="font-display text-[22px] leading-tight font-bold tracking-[-0.03em]">{props.title}</h2>
            <p class="mt-1 text-xs text-muted">{props.subtitle}</p>
          </div>
          <button
            type="button"
            class="grid size-7 place-items-center rounded-lg text-muted hover:bg-base-300 hover:text-base-content"
            aria-label={t("Fermer")}
            title={t("Fermer")}
            onClick={() => { props.onClose(); }}
          >
            <Icon name="close" size={16} />
          </button>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto px-6 py-4">{props.children()}</div>
      </section>
    </div>
  );
}

function sortMatchups(rows: readonly ResolvedCounter[], sort: MatchupSort): readonly ResolvedCounter[] {
  if (sort === "games") {
    return rows.toSorted((a, b) => b.games - a.games);
  }
  const sorted = rows.toSorted((a, b) => a.winRate - b.winRate);
  return sort === "hard" ? sorted : sorted.toReversed();
}

function formatGap(gap: number): string {
  const points = Math.round(gap * 1000) / 10;
  return `${points > 0 ? "+" : ""}${points.toFixed(1).replace(".", ",")}`;
}

function MatchupRow(props: {
  readonly entry: ResolvedCounter;
  readonly base: number;
  readonly mine: WinRate | null;
  readonly onPick: (name: string) => void;
}): JSX.Element {
  const gap = (): number => props.entry.winRate - props.base;
  return (
    <tr class="cursor-pointer border-t border-line hover:bg-base-300" onClick={() => { props.onPick(props.entry.championName); }}>
      <td class="py-1.5 pr-3">
        <span class="flex items-center gap-2.5 font-semibold">
          <GameIcon src={championIconUrl(props.entry.championName)} label={props.entry.championName} size={26} round />
          {props.entry.championName}
        </span>
      </td>
      <td class="pr-3 text-right font-bold tabular-nums" classList={{ "text-error": gap() < 0, "text-success": gap() >= 0 }}>
        {formatWinRate(props.entry.winRate)}
      </td>
      <td class="pr-3 text-right text-base-content/70 tabular-nums">{formatGap(gap())}</td>
      <td class="pr-3 text-right text-muted tabular-nums">{formatGamesExact(props.entry.games)}</td>
      <td class="text-right text-base-content/70 tabular-nums">
        {props.mine === null ? "—" : `${formatWinRatio(props.mine.wins, props.mine.games)} · ${String(props.mine.games)}`}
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
    <Sheet title={`${props.champion} · ${t("matchups")}`} subtitle={`${String(props.matchups.length)} ${t("adversaires classés. Clique une ligne pour voir le build contre lui.")}`} onClose={props.onClose}>
      {() => (<>
      <div class="mb-3 flex items-center gap-3">
        <input
          type="text"
          value={filter()}
          placeholder={t("Filtrer")}
          aria-label={t("Filtrer les matchups")}
          class="h-8 w-56 rounded-lg border border-line bg-panel px-3 text-[13px] outline-none placeholder:text-muted focus:border-frame"
          onInput={(event) => { setFilter(event.currentTarget.value); }}
        />
        <SegmentedControl
          dense
          ariaLabel={t("Trier")}
          value={sort()}
          segments={[
            { id: "hard", label: t("Le contrent") },
            { id: "easy", label: t("Il domine") },
            { id: "games", label: t("Parties") },
          ]}
          onChange={(next) => { setSort(next); }}
        />
      </div>
      <table class="w-full text-[13px]">
        <thead>
          <tr class="text-right">
            <th class="scio-label pb-2 text-left">{t("Adversaire")}</th>
            <th class="scio-label pr-3 pb-2">{t("Victoire")}</th>
            <th class="scio-label pr-3 pb-2">{t("Écart")}</th>
            <th class="scio-label pr-3 pb-2">{t("Parties")}</th>
            <th class="scio-label pb-2">{t("Ton bilan")}</th>
          </tr>
        </thead>
        <tbody>
          <For each={rows()}>
            {(entry) => (
              <MatchupRow
                entry={entry}
                base={props.base}
                mine={findWinRate(props.personal, props.champion, entry.championName)}
                onPick={props.onPick}
              />
            )}
          </For>
        </tbody>
      </table>
      <Show when={rows().length === 0}>
        <p class="py-6 text-center text-xs text-muted">{t("Aucun matchup ne correspond.")}</p>
      </Show>
      </>)}
    </Sheet>
  );
}
