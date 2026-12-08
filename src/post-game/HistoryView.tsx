import { Match, Show, Switch, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { AiProvider, EloBracket } from "../shared/types";
import { DebriefDetail } from "./DebriefView";
import { MatchList } from "./MatchList";
import { PersonalStatsPanel } from "./PersonalStatsPanel";
import { ProfilesView } from "./ProfilesView";

export type HistoryTab = "games" | "progress" | "profiles";

export function HistoryView(props: {
  readonly memory: Memory;
  readonly aiProvider: AiProvider;
  readonly elo: EloBracket;
  readonly tab: HistoryTab;
  readonly onOpenDebrief: (matchId: number) => void;
}): JSX.Element {
  return (
    <Switch
      fallback={
        <div class="-mt-3.5 -mr-5 -mb-3.5 -ml-7 grid h-[calc(100%+1.75rem)] grid-cols-[300px_minmax(0,1fr)] max-[999px]:grid-cols-[260px_minmax(0,1fr)]">
          <MatchList memory={props.memory} />
          <div class="min-h-0 overflow-y-auto">
            <Show when={props.memory.selected()}>
              {(debrief) => <DebriefDetail debrief={debrief()} memory={props.memory} aiProvider={props.aiProvider} elo={props.elo} />}
            </Show>
          </div>
        </div>
      }
    >
      <Match when={props.tab === "profiles"}>
        <ProfilesView memory={props.memory} onOpenDebrief={props.onOpenDebrief} />
      </Match>
      <Match when={props.memory.matches().length === 0}>
        <p class="scio-panel mx-auto mt-10 max-w-md px-6 py-10 text-center text-sm text-muted">
          <b class="mb-1 block font-display text-[15px] text-base-content">{t("Aucune partie enregistrée")}</b>
          {t("Termine une partie : son débrief et ta progression apparaîtront ici.")}
        </p>
      </Match>
      <Match when={props.tab === "progress"}>
        <div class="pt-2">
          <PersonalStatsPanel stats={props.memory.stats()} />
        </div>
      </Match>
    </Switch>
  );
}
