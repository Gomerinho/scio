import { createSignal, For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { MatchRecord } from "../shared/memory-types";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import { formatKda, isAram, OutcomeWord } from "./DebriefParts";

type ModeFilter = "all" | "rift" | "aram";

const FILTERS: readonly Segment<ModeFilter>[] = [
  { id: "all", label: "Tous" },
  { id: "rift", label: "Faille" },
  { id: "aram", label: "ARAM" },
];

export const gamesIn = (matches: readonly MatchRecord[], aram: boolean): readonly MatchRecord[] => matches.filter((match) => isAram(match) === aram);

const DAY_MS = 86_400_000;

export function dayLabel(epochMs: number, now: Date): string {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const day = new Date(epochMs);
  const start = new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime();
  if (start === today) {
    return t("Aujourd'hui");
  }
  if (start === today - DAY_MS) {
    return t("Hier");
  }
  return day.toLocaleDateString("fr-FR", { weekday: "short", day: "numeric", month: "short" });
}

export function hourOf(epochMs: number): string {
  return new Date(epochMs).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

function groupByDay(matches: readonly MatchRecord[]): readonly (readonly [string, readonly MatchRecord[]])[] {
  const now = new Date();
  const groups: [string, MatchRecord[]][] = [];
  for (const match of matches) {
    const label = dayLabel(match.endedAtMs, now);
    const last = groups.at(-1);
    if (last?.[0] === label) {
      last[1].push(match);
    } else {
      groups.push([label, [match]]);
    }
  }
  return groups;
}

export function MatchTip(props: { readonly match: MatchRecord }): JSX.Element {
  return (
    <>
      <b class="font-semibold">{props.match.champion}</b>
      <Show when={props.match.opponent}>{(opponent) => <> {t("contre")} {opponent()}</>}</Show>
      <span class="block text-base-content/70">{formatKda(props.match)}, {dayLabel(props.match.endedAtMs, new Date()).toLowerCase()} {hourOf(props.match.endedAtMs)}</span>
    </>
  );
}

export function MatchRow(props: { readonly match: MatchRecord; readonly when: string; readonly shown?: boolean; readonly onSelect: () => void }): JSX.Element {
  return (
    <li>
      <button
        type="button" aria-current={props.shown === true ? "true" : undefined}
        class="-mx-2 grid w-[calc(100%+16px)] grid-cols-[44px_minmax(0,1fr)_80px_72px_88px_16px] items-center gap-4 rounded-sm px-2 py-2 text-left hover:bg-panel"
        classList={{ "bg-panel": props.shown === true }}
        onClick={() => { props.onSelect(); }}
      >
        <GameIcon src={championIconUrl(props.match.champion)} label={props.match.champion} size={44} round />
        <span class="min-w-0">
          <span class="block truncate font-semibold">{props.match.champion}</span>
          <span class="block truncate text-xs text-muted">
            <Show when={props.match.opponent} fallback={isAram(props.match) ? "ARAM" : t("Faille")}>{(opponent) => <>{t("contre")} {opponent()}</>}</Show>
          </span>
        </span>
        <OutcomeWord outcome={props.match.outcome} />
        <span class="text-right">{formatKda(props.match)}</span>
        <span class="text-right text-muted">{props.when}</span>
        <Icon name="chevronRight" size={16} class="text-muted" />
      </button>
    </li>
  );
}

export function MatchList(props: { readonly memory: Memory; readonly onClose: () => void; readonly onPick: (matchId: number) => void }): JSX.Element {
  const [filter, setFilter] = createSignal<ModeFilter>("all");
  const [query, setQuery] = createSignal("");
  const shown = (): readonly MatchRecord[] => {
    const needle = query().trim().toLowerCase();
    return props.memory.matches().filter((match) => {
      if (filter() !== "all" && isAram(match) !== (filter() === "aram")) {
        return false;
      }
      return needle === "" || `${match.champion} ${match.opponent ?? ""}`.toLowerCase().includes(needle);
    });
  };

  return (
    <section>
      <div class="flex h-12 items-center gap-4">
        <input
          ref={(el) => { queueMicrotask(() => { el.focus(); }); }}
          class="h-9 min-w-0 flex-1 rounded-sm bg-panel px-3 placeholder:text-muted"
          placeholder={t("Chercher un champion")} aria-label={t("Chercher un champion")} value={query()}
          onInput={(event) => { setQuery(event.currentTarget.value); }}
          onKeyDown={(event) => { if (event.key !== "Escape") { return; } if (query() === "") { props.onClose(); } else { setQuery(""); } }}
        />
        <SegmentedControl ariaLabel={t("Mode")} segments={FILTERS} value={filter()} onChange={(next) => { setFilter(next); }} />
        <button
          type="button" aria-label={t("Fermer la liste")} title={t("Fermer la liste")} onClick={() => { props.onClose(); }}
          class="grid size-12 shrink-0 place-items-center rounded-sm bg-panel text-muted hover:text-base-content"
        >
          <Icon name="close" size={20} />
        </button>
      </div>
      <For each={groupByDay(shown())} fallback={<p class="mt-8 text-muted">{t("Aucune partie ne correspond.")}</p>}>
        {([label, matches]) => (
          <>
            <h2 class="mt-8 mb-2 text-lg font-semibold">{label}</h2>
            <ul><For each={matches}>{(match) => <MatchRow match={match} when={hourOf(match.endedAtMs)} shown={props.memory.selected()?.record.id === match.id} onSelect={() => { props.onPick(match.id); }} />}</For></ul>
          </>
        )}
      </For>
    </section>
  );
}
