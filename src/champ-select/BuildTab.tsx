import { Show, type JSX } from "solid-js";

import { MatchupNoteEditor } from "../shared/MatchupNote";
import { BuildPending } from "../shared/Skeleton";
import { SkillOrderGrid } from "../shared/SkillOrder";
import type { BuildChoice, ChampSelectBundle, ChampSelectState, FlashKey } from "../shared/types";
import { BuildCard } from "./BuildCard";
import { RuneCard } from "./RuneCard";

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
  return (
    <div class="space-y-12">
      <BuildCard
        bundle={props.bundle} buildChoice={props.choices.buildChoice} flashKey={props.choices.flashKey}
        onSelectPage={props.choices.onSelectBuildPage} onSetFlashKey={props.choices.onSetFlashKey}
      />
      <RuneCard state={props.cs} runePages={props.bundle.runePages} selectedIdx={props.choices.runePageIdx} onSelect={props.choices.onSelectRunePage} />
      <Show when={props.opponent}>{(opponent) => <MatchupNoteEditor champion={props.cs.localChampion} opponent={opponent()} />}</Show>
      <SkillOrderGrid order={props.bundle.meta.skillOrder} priority={props.bundle.meta.skillPriority} />
    </div>
  );
}
