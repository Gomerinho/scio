import { For, Show, type JSX } from "solid-js";

import { formatGameTime, formatMatchDate, formatModeLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { MatchRecord } from "../shared/memory-types";
import type { AiProvider } from "../shared/types";
import { DebriefDetail, OUTCOME_LABELS, OUTCOME_TONES } from "./DebriefView";
import { PersonalStatsPanel } from "./PersonalStatsPanel";

function MatchRow(props: {
  readonly match: MatchRecord;
  readonly active: boolean;
  readonly onSelect: () => void;
}): JSX.Element {
  const kda = (): string => `${String(props.match.kills)}/${String(props.match.deaths)}/${String(props.match.assists)}`;

  return (
    <button
      type="button"
      aria-pressed={props.active}
      class="flex w-full items-center gap-2.5 rounded-[10px] border px-2.5 py-2 text-left transition-colors"
      classList={{
        "border-frame bg-base-300": props.active,
        "border-transparent hover:bg-base-200": !props.active,
      }}
      onClick={() => { props.onSelect(); }}
    >
      <GameIcon src={championIconUrl(props.match.champion)} label={props.match.champion} size={36} round />
      <span class="min-w-0 flex-1">
        <span class="block truncate text-[13px] font-semibold">
          {props.match.champion}
          <Show when={props.match.opponent}>{(opponent) => <span class="font-normal text-muted"> vs {opponent()}</span>}</Show>
        </span>
        <span class="block truncate text-xs text-muted">
          {formatModeLabel(props.match.mode)} · {formatMatchDate(props.match.endedAtMs)}
        </span>
      </span>
      <span class="shrink-0 text-right tabular-nums">
        <span class={`block text-[13px] font-semibold ${OUTCOME_TONES[props.match.outcome]}`}>{OUTCOME_LABELS[props.match.outcome]}</span>
        <span class="block text-xs text-muted">
          {kda()} · {props.match.creepScore} CS · {formatGameTime(props.match.durationSec)}
        </span>
      </span>
    </button>
  );
}

export function HistoryView(props: { readonly memory: Memory; readonly aiProvider: AiProvider }): JSX.Element {
  return (
    <div class="space-y-3.5">
      <Show
        when={props.memory.matches().length > 0}
        fallback={
          <>
            <p class="scio-panel px-6 py-10 text-center text-sm text-muted">
              {t("Aucune partie enregistrée. Termine une partie : son débrief et ton historique apparaîtront ici.")}
            </p>
            <PersonalStatsPanel stats={props.memory.stats()} />
          </>
        }
      >
        <div class="grid items-start gap-3.5 lg:grid-cols-[27rem_minmax(0,1fr)]">
          <div class="min-w-0 space-y-3.5">
            <section class="scio-panel space-y-1 p-2">
              <h2 class="scio-label px-2.5 pt-1.5 pb-1">{t("Dernières parties")}</h2>
              <For each={props.memory.matches()}>
                {(match) => (
                  <MatchRow
                    match={match}
                    active={props.memory.selected()?.record.id === match.id}
                    onSelect={() => { void props.memory.select(match.id); }}
                  />
                )}
              </For>
            </section>
            <PersonalStatsPanel stats={props.memory.stats()} single />
          </div>
          <div class="min-w-0 space-y-3.5">
            <Show when={props.memory.selected()}>
              {(debrief) => <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.aiProvider} />}
            </Show>
          </div>
        </div>
      </Show>
    </div>
  );
}
