import { Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { findWinRate, type Memory } from "../shared/memory";
import type { BuildPage } from "../shared/meta-types";
import { BuildBar, type OpponentProps } from "./BuildBar";
import { ChampionHero, NoteBar } from "./ChampionHero";
import { BottomSplit, PageDetails } from "./ChampionDetails";
import { lastOutcomes, quickOpponents, recentOpponents, type ChampionsState } from "./champions-model";
import type { ExploreResult } from "./ipc-explorer";

const SHOWN_PAGES = 2;

interface SheetProps {
  readonly result: ExploreResult;
  readonly state: ChampionsState;
  readonly memory: Memory;
  readonly names: readonly string[];
  readonly onOpenMatchups: () => void;
}

function opponentProps(sheet: SheetProps): OpponentProps | null {
  if (sheet.state.mode() === "aram") {
    return null;
  }
  const recent = recentOpponents(sheet.memory.matches(), sheet.result.champion);
  return {
    names: sheet.names.filter((name) => name !== sheet.result.champion),
    quick: quickOpponents(recent, sheet.result.matchups, sheet.result.opponent),
    recent,
    matchups: sheet.result.matchups,
    base: sheet.result.winRate,
    selected: sheet.state.opponent(),
    onPick: sheet.state.pickOpponent,
  };
}

export function ChampionSheet(props: SheetProps): JSX.Element {
  const pages = (): readonly BuildPage[] => props.result.buildPages.slice(0, SHOWN_PAGES);
  const page = (): BuildPage | null => pages().find((entry) => entry.id === props.state.pageId()) ?? pages()[0] ?? null;
  const recommendedId = (): string | null => (props.result.opponent !== null && props.result.matchupBuild ? (pages()[0]?.id ?? null) : null);
  const aram = (): boolean => props.state.mode() === "aram";
  const personal = (): ReturnType<typeof findWinRate> => (aram() ? null : findWinRate(props.memory.stats().rift.champions, props.result.champion));
  return (
    <>
      <ChampionHero result={props.result} scope={aram() ? t("ARAM du Chaos") : formatRoleLabel(props.state.role())} personal={personal()} />
      <Show when={props.result.opponent}>
        {(opponent) => (
          <NoteBar
            champion={props.result.champion}
            opponent={opponent()}
            outcomes={lastOutcomes(props.memory.matches(), props.result.champion, opponent())}
          />
        )}
      </Show>
      <div class="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <BuildBar
          pages={pages()}
          activeId={page()?.id ?? null}
          recommendedId={recommendedId()}
          opponent={opponentProps(props)}
          onSelectPage={(id) => { props.state.setPageId(id); }}
        />
        <Show when={page()}>
          {(active) => <PageDetails result={props.result} page={active()} runeIdx={props.state.runeIdx()} />}
        </Show>
        <BottomSplit result={props.result} state={props.state} onOpenMatchups={props.onOpenMatchups} />
      </div>
    </>
  );
}
