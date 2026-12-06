import { Show, type JSX } from "solid-js";

import { PageContent } from "../PageContent";
import { DebugBar } from "../shared/DebugBar";
import type { ScioStore } from "../shared/store";
import { Banner, UpdateBanner } from "../UpdateBanner";
import { ImportBar } from "./ImportBar";
import { PageTopBar } from "./PageTopBar";
import { Rail } from "./Rail";
import { Toasts } from "./toasts";
import { createShell } from "./useShell";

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
          <DebugBar
            activeScenario={props.store.snapshot().activeScenario} isMock={props.store.snapshot().isMock} phase={shell.phase()}
            onSelectScenario={(scenario) => void props.store.loadScenario(scenario)}
            onSwitchToLive={() => void props.store.setDataSource("live")}
            onAdvanceTime={(delta) => void props.store.advanceTime(delta)}
            onSimulateBack={(gold) => void props.store.simulateBack(gold)}
            onToggleCombat={() => void props.store.toggleCombat()}
          />
        </Show>
      </div>
    </div>
  );
}
