import { createEffect, createMemo, createResource, createSignal, onCleanup, Show, type JSX, type Resource } from "solid-js";

import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { ScioStore } from "../shared/store";
import { ChampionSheet } from "./ChampionSheet";
import { ChampionsBar } from "./ChampionsBar";
import { defaultRole, POOL_ROLES, recentChampions, type ChampionsShell } from "./champions-model";
import { exploreChampion, type ExploreResult, type ExploreRole } from "./ipc-explorer";
import { PoolSheetBody } from "./PoolRoleRow";
import { MatchupsSheet, Sheet } from "./Sheets";

export { defaultRole, type ChampionsShell };

const RECENT_LIMIT = 8;

interface ExploreRequest {
  readonly champion: string;
  readonly opponent: string | null;
  readonly role: ExploreRole;
}

interface PageProps {
  readonly store: ScioStore;
  readonly memory: Memory;
  readonly shell: ChampionsShell;
  readonly onBackToHub: () => void;
}

function Notice(props: { readonly text: string }): JSX.Element {
  return <p role="status" class="px-6 py-14 text-center text-sm text-muted">{props.text}</p>;
}

function EmptyChampions(props: { readonly onManagePool: () => void }): JSX.Element {
  return (
    <div class="flex flex-col items-center gap-3 px-6 py-14">
      <p role="status" class="text-center text-sm text-muted">{t("Cherche un champion pour voir ses builds et ses counters, ou ajoute tes champions à ton pool pour les retrouver ici.")}</p>
      <button type="button" class="btn btn-sm btn-neutral border-frame" onClick={() => { props.onManagePool(); }}>
        {t("Configurer ton pool")}
      </button>
    </div>
  );
}

function ExploreError(props: { readonly message: string; readonly opponent: string | null; readonly onClearOpponent: () => void }): JSX.Element {
  return (
    <div class="flex flex-col items-center gap-3 px-6 py-14">
      <p role="alert" class="text-center text-sm text-error">{props.message}</p>
      <Show when={props.opponent}>
        {(name) => (
          <button type="button" class="btn btn-sm btn-neutral border-frame" onClick={() => { props.onClearOpponent(); }}>
            {t("Retirer")} {name()}
          </button>
        )}
      </Show>
    </div>
  );
}

function useDefaultChampion(props: PageProps): void {
  createEffect(() => {
    const { state, pool } = props.shell;
    if (state.champion() !== null || props.store.championNames().length === 0) {
      return;
    }
    const current = pool.pool();
    const candidate = recentChampions(props.memory.matches(), 1)[0] ?? POOL_ROLES.flatMap((role) => current[role])[0];
    if (candidate !== undefined) {
      state.pickChampion(candidate, defaultRole(candidate, current, props.memory.matches()));
    }
  });
}

interface Explored {
  readonly request: ExploreRequest;
  readonly data: ExploreResult;
}

function useExplore(props: PageProps): { readonly result: Resource<Explored>; readonly shown: () => ExploreResult | undefined } {
  const request = createMemo<ExploreRequest | null>(() => {
    const { state } = props.shell;
    const champion = state.champion();
    if (champion === null) {
      return null;
    }
    const aram = state.mode() === "aram";
    return { champion, opponent: aram ? null : state.opponent(), role: aram ? "aramMayhem" : state.role() };
  });
  const [result] = createResource(request, async (req) => ({ request: req, data: await exploreChampion(req.champion, req.opponent, req.role) }));
  const shown = (): ExploreResult | undefined => {
    const latest = result.error === undefined ? result.latest : undefined;
    const req = request();
    return latest !== undefined && req !== null && latest.request.champion === req.champion && latest.request.role === req.role ? latest.data : undefined;
  };
  return { result, shown };
}

export function ChampionsPage(props: PageProps): JSX.Element {
  const [matchupsOpen, setMatchupsOpen] = createSignal(false);
  useDefaultChampion(props);
  onCleanup(() => { props.shell.closePool(); });
  const { result, shown } = useExplore(props);
  const state = (): ChampionsShell["state"] => props.shell.state;
  const pickChampion = (name: string): void => {
    state().pickChampion(name, defaultRole(name, props.shell.pool.pool(), props.memory.matches()));
  };
  return (
    <div class="-mt-3.5 -mr-5 -mb-3.5 -ml-7 flex h-[calc(100%+1.75rem)] flex-col overflow-hidden">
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
      <Show when={state().champion() !== null} fallback={<EmptyChampions onManagePool={() => { props.shell.openPool(); }} />}>
        <Show when={result.error === undefined} fallback={<ExploreError message={result.error instanceof Error ? result.error.message : String(result.error)} opponent={state().opponent()} onClearOpponent={() => { state().pickOpponent(null); }} />}>
          <Show when={shown()} fallback={<Notice text={t("Chargement de la méta…")} />}>
            {(data) => (
              <ChampionSheet
                result={data()}
                state={state()}
                memory={props.memory}
                names={props.store.championNames()}
                onOpenMatchups={() => { setMatchupsOpen(true); }}
              />
            )}
          </Show>
        </Show>
      </Show>
      <Show when={matchupsOpen() ? shown() : undefined}>
        {(data) => (
          <MatchupsSheet
            champion={data().champion}
            matchups={data().matchups}
            base={data().winRate}
            personal={props.memory.stats().rift.matchups}
            onPick={(name) => { state().pickOpponent(name); setMatchupsOpen(false); }}
            onClose={() => { setMatchupsOpen(false); }}
          />
        )}
      </Show>
      <Show when={props.shell.poolOpen()}>
        <Sheet
          title={t("Ton champion pool")}
          subtitle={t("Mis en avant dans la recherche Champions et dans le Draft de Champ Select.")}
          onClose={() => { if (props.shell.closePool()) { props.onBackToHub(); } }}
        >
          {() => (
            <PoolSheetBody
              roles={POOL_ROLES}
              pool={props.shell.pool.pool()}
              names={props.store.championNames()}
              stats={props.memory.stats().rift}
              onImportHistory={props.memory.importHistory}
              onChange={props.shell.pool.change}
            />
          )}
        </Sheet>
      </Show>
    </div>
  );
}
