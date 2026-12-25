import { createEffect, createSignal, on, onCleanup, Show, type JSX } from "solid-js";

import type { PoolRoleKey } from "../shared/types";
import { ChampionDrawers } from "./ChampionDrawers";
import { ChampionList } from "./ChampionList";
import { defaultRole, mainRole, recentChampions, type ChampionsState } from "./champions-model";
import { SheetBar } from "./ChampionsBar";
import { useChampionIndex, useExplore, type ChampionsPageProps } from "./explore-state";
import { OpenedChampion } from "./OpenedChampion";

const RECENT_LIMIT = 8;

export function ChampionsPage(props: ChampionsPageProps): JSX.Element {
  const [matchupsOpen, setMatchupsOpen] = createSignal(false);
  let root: HTMLDivElement | undefined;
  onCleanup(() => { props.shell.closePool(); });
  const index = useChampionIndex(props);
  const explore = useExplore(props);
  const state = (): ChampionsState => props.shell.state;
  const recent = (): readonly string[] => recentChampions(props.memory.matches(), RECENT_LIMIT);
  const openPool = (): void => { props.shell.openPool(); };
  const pickChampion = (name: string, role: PoolRoleKey | null = null): void => {
    state().pickChampion(name, role ?? defaultRole(name, props.shell.pool.pool(), props.memory.matches(), mainRole(index() ?? [], name)));
  };
  createEffect(on(() => state().champion(), (champion) => {
    root?.closest("main")?.scrollTo({ top: champion === null ? state().listScroll() : 0 });
  }));
  return (
    <div ref={(el) => { root = el; }}>
      <div class="space-y-8" inert={props.shell.poolOpen() || matchupsOpen()}>
        <Show
          when={state().champion()}
          fallback={
            <ChampionList
              state={state()} names={props.store.championNames()} index={index()} pool={props.shell.pool.pool()} recent={recent()}
              onPick={(name, role) => {
                state().setListScroll(root?.closest("main")?.scrollTop ?? 0);
                pickChampion(name, role);
              }}
              onOpenPool={openPool}
            />
          }
        >
          {(champion) => (
            <>
              <SheetBar state={state()} pool={props.shell.pool.pool()} names={props.store.championNames()} recent={recent()} onOpenPool={openPool} onPick={pickChampion} />
              <OpenedChampion champion={champion()} explore={explore} page={props} onOpenMatchups={() => { setMatchupsOpen(true); }} />
            </>
          )}
        </Show>
      </div>
      <ChampionDrawers page={props} data={matchupsOpen() ? explore.shown() : undefined} onClose={() => { setMatchupsOpen(false); }} />
    </div>
  );
}
