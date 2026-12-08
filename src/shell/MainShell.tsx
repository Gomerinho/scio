import { createSignal, For, Show, type JSX } from "solid-js";

import { PageContent } from "../PageContent";
import type { ScioStore } from "../shared/store";
import type { AppPhase, MockScenarioId } from "../shared/types";
import { Banner, UpdateBanner } from "../UpdateBanner";
import { ImportBar } from "./ImportBar";
import { PageTopBar } from "./PageTopBar";
import { Rail } from "./Rail";
import { Toasts } from "./toasts";
import { createShell } from "./useShell";

const SCENARIOS: readonly (readonly [MockScenarioId, string])[] = [
  ["idle", "Veille"],
  ["champSelectRanked", "1. Champ Select"],
  ["champSelectAram", "1b. Champ Select ARAM"],
  ["inGameRift", "2. Faille"],
  ["inGameAram", "3. ARAM"],
  ["inGameMayhem", "4. Mayhem"],
];

function DebugBar(props: { readonly store: ScioStore; readonly phase: AppPhase }): JSX.Element {
  const [gold, setGold] = createSignal(1420);
  const isMock = (): boolean => props.store.snapshot().isMock;
  const active = (): MockScenarioId => props.store.snapshot().activeScenario;
  const disabled = (): boolean => !isMock() || props.phase !== "inGame";
  return (
    <footer data-dev-bar class="border-t border-base-300 bg-base-200 px-4 py-2.5">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1.5">
          <button type="button" class="btn btn-xs" classList={{ "btn-success": !isMock(), "btn-outline": isMock() }} onClick={() => void props.store.setDataSource("live")}>
            Live LoL
          </button>
          <span class="badge badge-warning badge-xs font-semibold">MOCK DEV</span>
          <For each={SCENARIOS}>
            {([id, label]) => (
              <button
                type="button"
                class="btn btn-xs"
                classList={{ "btn-primary": isMock() && active() === id, "btn-ghost": !isMock() || active() !== id }}
                onClick={() => void props.store.loadScenario(id)}
              >
                {label}
              </button>
            )}
          </For>
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          <button type="button" class="btn btn-xs btn-outline tabular-nums" disabled={disabled()} onClick={() => void props.store.advanceTime(30)}>+30s</button>
          <button type="button" class="btn btn-xs btn-outline tabular-nums" disabled={disabled()} onClick={() => void props.store.advanceTime(120)}>+2m</button>
          <input
            type="number"
            min="0"
            max="20000"
            step="100"
            value={gold()}
            class="input input-bordered input-xs w-20 tabular-nums"
            disabled={disabled()}
            onInput={(event) => {
              const parsed = Math.trunc(Number(event.currentTarget.value));
              if (!Number.isNaN(parsed) && parsed >= 0) { setGold(parsed); }
            }}
          />
          <button type="button" class="btn btn-xs btn-accent" disabled={disabled()} onClick={() => void props.store.simulateBack(gold())}>Back</button>
          <button type="button" class="btn btn-xs btn-outline" disabled={disabled()} onClick={() => void props.store.toggleCombat()}>Combat</button>
        </div>
      </div>
    </footer>
  );
}

export function MainShell(props: { readonly store: ScioStore }): JSX.Element {
  const shell = createShell(props);
  return (
    <div class="grid h-screen grid-cols-[72px_minmax(0,1fr)] grid-rows-1 bg-base-100 text-base-content">
      <Rail
        page={shell.page()} phase={shell.phase()} isMock={props.store.snapshot().isMock}
        version={shell.updater.currentVersion()} onSelect={(next) => { shell.setPage(next); }}
      />
      <div class="flex min-w-0 flex-col">
        <PageTopBar
          page={shell.page()} store={props.store} tab={shell.champSelectTab()}
          onSelectTab={(next) => { shell.setChampSelectTab(next); }}
          historyTab={shell.historyTab()} onSelectHistoryTab={(next) => { shell.setHistoryTab(next); }}
          matchCount={shell.memory.matches().length}
          onEditLayout={() => {
            if (shell.page() !== "overlay" && !(shell.page() === "game" && shell.phase() === "inGame")) {
              shell.setPage("overlay");
            }
          }}
        />
        <div class="relative min-h-0 flex-1">
          <main class="h-full space-y-3.5 overflow-y-auto pt-3.5 pr-5 pb-3.5 pl-7">
            <Show when={props.store.overlayStatus().hotkeyError}>
              {(err) => <Banner tone="warning" icon="alert">{() => err()}</Banner>}
            </Show>
            <Show when={shell.memoryError()}>
              {(msg) => <Banner tone="error" icon="alert">{() => msg()}</Banner>}
            </Show>
            <UpdateBanner updater={shell.updater} />
            <PageContent
              page={shell.page()} store={props.store} updater={shell.updater} memory={shell.memory}
              champSelectTab={shell.champSelectTab()} historyTab={shell.historyTab()}
              runePageIdx={shell.runePageIdx()} onSelectRunePage={(idx) => { shell.setRunePageIdx(idx); }}
              champions={shell.champions} onOpenPage={(next) => { shell.setPage(next); }}
              onOpenHistory={(tab, matchId) => {
                shell.setHistoryTab(tab);
                if (matchId !== null) { void shell.memory.select(matchId); }
                shell.setPage("history");
              }}
            />
          </main>
          <Toasts />
        </div>
        <Show when={shell.page() === "game" ? props.store.snapshot().champSelect : null}>
          {(cs) => (
            <Show when={props.store.champSelectBundle()}>
              {(bundle) => <ImportBar store={props.store} cs={cs()} bundle={bundle()} runePageIdx={shell.runePageIdx()} />}
            </Show>
          )}
        </Show>
        <Show when={import.meta.env.DEV}>
          <DebugBar store={props.store} phase={shell.phase()} />
        </Show>
      </div>
    </div>
  );
}
