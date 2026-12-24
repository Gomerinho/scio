import { createSignal, Match, onCleanup, Show, Switch, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { ChampionDrawers } from "./ChampionDrawers";
import { ChampionPortrait } from "./ChampionHero";
import { defaultRole, recentChampions, type ChampionsShell } from "./champions-model";
import { ChampionsBar } from "./ChampionsBar";
import { ChampionSheet } from "./ChampionSheet";
import { EmptyChampions, ExploreError } from "./ChampionStates";
import { useDefaultChampion, useExplore, type ChampionsPageProps } from "./explore-state";
import { Versus } from "./Versus";

const RECENT_LIMIT = 8;

export function ChampionsPage(props: ChampionsPageProps): JSX.Element {
  const [matchupsOpen, setMatchupsOpen] = createSignal(false);
  useDefaultChampion(props);
  onCleanup(() => { props.shell.closePool(); });
  const { failure, shown } = useExplore(props);
  const state = (): ChampionsShell["state"] => props.shell.state;
  const pickChampion = (name: string): void => {
    state().pickChampion(name, defaultRole(name, props.shell.pool.pool(), props.memory.matches()));
  };
  return (
    <div class="space-y-8">
      <ChampionsBar
        champion={state().champion()}
        names={props.store.championNames()}
        recent={recentChampions(props.memory.matches(), RECENT_LIMIT)}
        pool={props.shell.pool.pool()}
        mode={state().mode()}
        role={state().role()}
        onPickChampion={pickChampion}
        onMode={(mode) => { state().selectMode(mode); }}
        onRole={(role) => { state().selectRole(role); }}
        onManagePool={() => { props.shell.openPool(); }}
      />
      <Show when={state().champion()} fallback={<EmptyChampions onManagePool={() => { props.shell.openPool(); }} />}>
        {(champion) => (
          <>
            <ChampionPortrait champion={champion()} result={shown()} state={state()} memory={props.memory} />
            <Switch fallback={<p role="status" class="pt-12 text-muted">{t("Chargement de la méta…")}</p>}>
              <Match when={failure()}>{(message) => <ExploreError message={message()} opponent={state().opponent()} onClearOpponent={() => { state().pickOpponent(null); }} />}</Match>
              <Match when={shown()}>
                {(data) => (
                  <ChampionSheet
                    result={data()} state={state()} memory={props.memory} names={props.store.championNames()}
                    versus={(noted) => <Versus data={data()} state={state()} noted={noted} onOpenAll={() => { setMatchupsOpen(true); }} />}
                  />
                )}
              </Match>
            </Switch>
          </>
        )}
      </Show>
      <ChampionDrawers page={props} data={matchupsOpen() ? shown() : undefined} onClose={() => { setMatchupsOpen(false); }} />
    </div>
  );
}
