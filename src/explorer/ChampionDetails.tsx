import { createResource, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { listNotedOpponents } from "../shared/ipc";
import type { BuildPage, ExploreResult } from "../shared/types";
import { AugmentCard } from "./AugmentCard";
import { BuildLine } from "./BuildLine";
import { whyText, type ChampionsState } from "./champions-model";
import { MatchupCard } from "./MatchupCard";
import { RunesWide, SkillOrderGrid } from "./RunesPanel";

function WhyRow(props: { readonly result: ExploreResult; readonly page: BuildPage; readonly runeIdx: number }): JSX.Element {
  const adaptations = (): readonly string[] => props.result.runePages[props.runeIdx]?.adaptations ?? [];
  const text = (): string | null => whyText(props.page, props.result.opponent, adaptations());
  return (
    <div class="flex items-center gap-3.5 px-6 pt-3 max-[999px]:px-[18px]">
      <Show when={text()}>
        {(line) => (
          <p class="flex min-w-0 flex-1 items-baseline gap-2.5 text-[12.5px] leading-[1.4] text-base-content/70 before:w-0.5 before:shrink-0 before:self-stretch before:rounded-sm before:bg-signal before:content-['']">
            {line()}
          </p>
        )}
      </Show>
      <Show when={props.result.opponent !== null && !props.result.matchupBuild}>
        <p class="text-xs whitespace-nowrap text-muted">
          {t("Pas de build dédié contre")} {props.result.opponent} {t(": trop peu de parties.")}
        </p>
      </Show>
    </div>
  );
}

export function PageDetails(props: { readonly result: ExploreResult; readonly page: BuildPage; readonly runeIdx: number }): JSX.Element {
  return (
    <>
      <WhyRow result={props.result} page={props.page} runeIdx={props.runeIdx} />
      <BuildLine
        page={props.page}
        baseSpells={props.result.baseSpells}
        opponent={props.result.opponent}
        matchupBuild={props.result.matchupBuild}
        priority={props.result.skillPriority}
      />
    </>
  );
}

export function BottomSplit(props: {
  readonly result: ExploreResult;
  readonly state: ChampionsState;
  readonly note: () => JSX.Element;
  readonly onOpenMatchups: () => void;
}): JSX.Element {
  const [noted] = createResource(
    () => ({ champion: props.result.champion, opponent: props.state.opponent() }),
    (pair) => listNotedOpponents(pair.champion),
    { initialValue: [] },
  );
  return (
    <div class="mt-3.5 grid flex-1 grid-cols-[minmax(0,1.9fr)_minmax(0,1fr)] border-t border-line">
      <div class="min-w-0 pt-4 pr-[22px] pb-3.5 pl-6">
        <RunesWide
          pages={props.result.runePages}
          selected={props.state.runeIdx()}
          opponent={props.result.opponent}
          onSelect={(idx) => { props.state.setRuneIdx(idx); }}
        />
        <SkillOrderGrid order={props.result.skillOrder} />
      </div>
      <Show when={props.state.mode() === "rift"} fallback={<AugmentCard augments={props.result.augments} />}>
        <MatchupCard
          matchups={props.result.matchups}
          base={props.result.winRate}
          selected={props.state.opponent()}
          noted={noted.error === undefined ? noted.latest : []}
          onPick={props.state.pickOpponent}
          onOpenAll={props.onOpenMatchups}
          note={props.note}
        />
      </Show>
    </div>
  );
}
