import { createResource, Show, type JSX } from "solid-js";

import { listNotedOpponents } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import { SkillOrderGrid } from "../shared/SkillOrder";
import type { ExploreResult } from "../shared/types";
import { BuildSection } from "./BuildSection";
import { lastOutcomes, recentOpponents, type ChampionsState } from "./champions-model";
import { DuelNote } from "./DuelNote";
import { OpponentPicker, type OpponentProps } from "./OpponentPicker";
import { RunesWide } from "./RunesPanel";

interface SheetProps {
  readonly result: ExploreResult;
  readonly state: ChampionsState;
  readonly memory: Memory;
  readonly names: readonly string[];
  readonly versus: (noted: readonly string[]) => JSX.Element;
}

function opponentProps(sheet: SheetProps): OpponentProps | null {
  if (sheet.state.mode() === "aram") {
    return null;
  }
  return {
    names: sheet.names.filter((name) => name !== sheet.result.champion),
    recent: recentOpponents(sheet.memory.matches(), sheet.result.champion),
    matchups: sheet.result.matchups,
    base: sheet.result.winRate,
    selected: sheet.state.opponent(),
    onPick: sheet.state.pickOpponent,
  };
}

export function ChampionSheet(props: SheetProps): JSX.Element {
  const [noted] = createResource(
    () => ({ champion: props.result.champion, opponent: props.state.opponent() }),
    (pair) => listNotedOpponents(pair.champion),
    { initialValue: [] },
  );
  return (
    <div class="space-y-12">
      <div class="space-y-6">
        <Show when={opponentProps(props)}>{(opponent) => <OpponentPicker opponent={opponent()} />}</Show>
        <BuildSection result={props.result} state={props.state} />
      </div>
      <RunesWide pages={props.result.runePages} selected={props.state.runeIdx()} opponent={props.result.opponent} onSelect={(idx) => { props.state.setRuneIdx(idx); }} />
      {props.versus(noted.error === undefined ? noted.latest : [])}
      <SkillOrderGrid order={props.result.skillOrder} priority={props.result.skillPriority} />
      <Show when={props.result.opponent}>
        {(opponent) => <DuelNote champion={props.result.champion} opponent={opponent()} outcomes={lastOutcomes(props.memory.matches(), props.result.champion, opponent())} />}
      </Show>
    </div>
  );
}
