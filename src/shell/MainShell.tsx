import { Show, type JSX } from "solid-js";

import { PageContent } from "../PageContent";
import type { ScioStore } from "../shared/store";
import { Banner, UpdateBanner } from "../UpdateBanner";
import { DebugBar } from "./DebugBar";
import { ImportBar } from "./ImportBar";
import { PageTopBar } from "./PageTopBar";
import { Rail } from "./Rail";
import { Toasts } from "./toasts";
import { createShell } from "./useShell";

export function MainShell(props: { readonly store: ScioStore }): JSX.Element {
  const shell = createShell(props);
  return (
    <div class="flex h-screen bg-base-100 text-sm text-base-content">
      <Rail
        page={shell.page()} phase={shell.phase()} isMock={props.store.snapshot().isMock}
        version={shell.updater.currentVersion()} onSelect={(next) => { shell.setPage(next); }}
      />
      <div class="flex min-w-0 flex-1 flex-col">
        <PageTopBar
          page={shell.page()} store={props.store} tab={shell.champSelectTab()}
          onSelectTab={(next) => { shell.setChampSelectTab(next); }}
          historyTab={shell.historyTab()} onSelectHistoryTab={(next) => { shell.setHistoryTab(next); }}
          onEditLayout={() => {
            if (shell.page() !== "overlay" && !(shell.page() === "game" && shell.phase() === "inGame")) {
              shell.setPage("overlay");
            }
          }}
        />
        <div class="relative min-h-0 flex-1">
          <main class="h-full space-y-6 overflow-y-auto px-6 pt-2 pb-12 lg:px-8">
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
