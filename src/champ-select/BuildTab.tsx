import { Show, type JSX } from "solid-js";

import { activePage } from "../shared/format";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import { BuildPending } from "../shared/Skeleton";
import type { BuildChoice, ChampSelectBundle, ChampSelectState, FlashKey } from "../shared/types";
import { BuildCard, Situations } from "./BuildCard";
import { RuneCard } from "./RuneCard";
import { SkillPath } from "./SkillPath";
import { SpellKeys } from "./SpellKeys";

export const PANEL = "min-w-0 rounded-sm border border-line p-3 @min-[900px]:p-4";

export interface BuildChoices {
  readonly buildChoice: BuildChoice;
  readonly flashKey: FlashKey;
  readonly runePageIdx: number;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onSelectRunePage: (idx: number) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
}

export function BuildLoading(props: { readonly cs: ChampSelectState; readonly error: string | null }): JSX.Element {
  return <Show when={props.cs.localChampionId > 0}><BuildPending error={props.error} /></Show>;
}

export function BuildTab(props: { readonly cs: ChampSelectState; readonly bundle: ChampSelectBundle; readonly choices: BuildChoices; readonly opponent: string | null }): JSX.Element {
  const spells = (): readonly [number, number] | null =>
    activePage(props.bundle.buildPages, props.choices.buildChoice.pageId)?.summonerSpells ?? props.bundle.meta.summonerSpells;
  return (
    <div class="grid grid-cols-[23fr_27fr] gap-3 @min-[900px]:grid-cols-2 @min-[900px]:gap-4">
      <div class={`${PANEL} space-y-3 @min-[900px]:space-y-4`}>
        <RuneCard state={props.cs} runePages={props.bundle.runePages} selectedIdx={props.choices.runePageIdx} onSelect={props.choices.onSelectRunePage} />
        <div class="grid gap-x-6 gap-y-3 @min-[900px]:grid-cols-[auto_minmax(0,1fr)]">
          <Show when={spells()}>{(pair) => <SpellKeys spells={pair()} flashKey={props.choices.flashKey} onSetFlashKey={props.choices.onSetFlashKey} />}</Show>
          <Show when={props.opponent}>{(opponent) => <MatchupNoteEditor champion={props.cs.localChampion} opponent={opponent()} />}</Show>
        </div>
      </div>
      <div class={`${PANEL} space-y-3 @min-[900px]:space-y-4`}>
        <BuildCard bundle={props.bundle} buildChoice={props.choices.buildChoice} onSelectPage={props.choices.onSelectBuildPage} />
        <SkillPath order={props.bundle.meta.skillOrder} priority={props.bundle.meta.skillPriority} />
        <Situations bundle={props.bundle} buildChoice={props.choices.buildChoice} />
      </div>
    </div>
  );
}
