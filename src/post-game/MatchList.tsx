import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGameTime } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { MatchRecord } from "../shared/memory-types";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import { formatKda, isAram, OUTCOME_LABELS, OUTCOME_TONES } from "./DebriefParts";

type ModeFilter = "all" | "rift" | "aram";

const FILTERS: readonly Segment<ModeFilter>[] = [
  { id: "all", label: "Tous" },
  { id: "rift", label: "Faille" },
  { id: "aram", label: "ARAM" },
];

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

function MatchRow(props: { readonly match: MatchRecord; readonly active: boolean; readonly onSelect: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-pressed={props.active}
      class="flex w-full items-center gap-2.5 rounded-[10px] border px-2.5 py-2 text-left transition-colors"
      classList={{ "border-frame bg-base-200": props.active, "border-transparent hover:bg-base-200": !props.active }}
      onClick={() => { props.onSelect(); }}
    >
      <GameIcon src={championIconUrl(props.match.champion)} label={props.match.champion} size={36} round />
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-semibold">
          {props.match.champion}
          <Show when={props.match.opponent}>{(opponent) => <span class="font-normal text-muted"> {t("contre")} {opponent()}</span>}</Show>
        </span>
        <span class="block truncate text-[11.5px] tabular-nums text-muted">
          {isAram(props.match) ? "ARAM" : t("Faille")} · {hourOf(props.match.endedAtMs)} · {formatGameTime(props.match.durationSec)}
        </span>
      </span>
      <span class="shrink-0 text-right">
        <span class="block text-[12.5px] font-semibold tabular-nums">{formatKda(props.match)}</span>
        <span class={`block text-[11.5px] font-semibold ${OUTCOME_TONES[props.match.outcome]}`}>{t(OUTCOME_LABELS[props.match.outcome])}</span>
      </span>
    </button>
  );
}

export function MatchList(props: { readonly memory: Memory }): JSX.Element {
  const [filter, setFilter] = createSignal<ModeFilter>("all");
  const [query, setQuery] = createSignal<string | null>(null);
  const shown = (): readonly MatchRecord[] => {
    const needle = query()?.trim().toLowerCase() ?? "";
    return props.memory.matches().filter((match) => {
      if (filter() !== "all" && isAram(match) !== (filter() === "aram")) {
        return false;
      }
      return needle === "" || `${match.champion} ${match.opponent ?? ""}`.toLowerCase().includes(needle);
    });
  };

  return (
    <aside class="flex min-h-0 flex-col border-r border-line">
      <div class="flex items-center gap-2 px-3.5 pt-3.5 pb-1.5">
        <Show
          when={query() !== null}
          fallback={<SegmentedControl ariaLabel={t("Mode")} segments={FILTERS} value={filter()} dense onChange={(next) => { setFilter(next); }} />}
        >
          <input
            ref={(el) => { queueMicrotask(() => { el.focus(); }); }}
            class="input input-sm h-[30px] min-w-0 flex-1 rounded-full"
            placeholder={t("Champion…")}
            aria-label={t("Chercher un champion")}
            value={query() ?? ""}
            onInput={(event) => { setQuery(event.currentTarget.value); }}
            onKeyDown={(event) => { if (event.key === "Escape") { setQuery(null); } }}
          />
        </Show>
        <span class="flex-1" />
        <button
          type="button"
          class="btn btn-ghost btn-sm btn-square"
          aria-label={query() === null ? t("Chercher un champion") : t("Fermer la recherche")}
          onClick={() => { setQuery(query() === null ? "" : null); }}
        >
          <Icon name={query() === null ? "search" : "close"} size={15} />
        </button>
      </div>
      <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        <For each={groupByDay(shown())} fallback={<p class="px-2.5 py-6 text-sm text-muted">{t("Aucune partie ne correspond.")}</p>}>
          {([label, matches]) => (
            <section>
              <h2 class="scio-label px-2.5 pt-3 pb-1.5">{label}</h2>
              <For each={matches}>
                {(match) => (
                  <MatchRow
                    match={match}
                    active={props.memory.selected()?.record.id === match.id}
                    onSelect={() => { void props.memory.select(match.id); }}
                  />
                )}
              </For>
            </section>
          )}
        </For>
      </div>
    </aside>
  );
}
