import type { JSX } from "solid-js";

import type { StatGroup } from "../shared/memory-types";
import type { ChampSelectBundle, ChampSelectState, FlashKey } from "../shared/types";
import { BuildCard } from "./BuildCard";
import { RuneCard } from "./RuneCard";

export function BuildTab(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle;
  readonly choicePageId: string | null;
  readonly flashKey: FlashKey;
  readonly runePageIdx: number;
  readonly personalStats: StatGroup;
  readonly opponent: string | null;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onSelectRunePage: (idx: number) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  return (
    <div class="grid gap-3.5 md:grid-cols-[minmax(0,1fr)_288px] lg:grid-cols-[minmax(0,1fr)_330px]">
      <BuildCard
        bundle={props.bundle}
        choicePageId={props.choicePageId}
        flashKey={props.flashKey}
        onSelectPage={props.onSelectBuildPage}
        onSetFlashKey={props.onSetFlashKey}
      />
      <RuneCard
        state={props.cs}
        runePages={props.bundle.runePages}
        selectedIdx={props.runePageIdx}
        opponent={props.opponent}
        stats={props.personalStats}
        onSelect={props.onSelectRunePage}
      />
    </div>
  );
}
