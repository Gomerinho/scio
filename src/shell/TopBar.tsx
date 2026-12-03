import { Show, type JSX } from "solid-js";

import { OverlayControls } from "../overlay/OverlayControls";
import type { ScioStore } from "../shared/store";

export function TopBar(props: {
  readonly title: string;
  readonly subtitle: string | null;
  readonly store: ScioStore;
  readonly onEditLayout: () => void;
  readonly children?: () => JSX.Element;
}): JSX.Element {
  return (
    <header class="flex h-14 shrink-0 items-center gap-[18px] border-b border-line pr-5 pl-7">
      <h1 class="scio-label shrink-0 text-[11px] text-base-content">{props.title}</h1>
      <Show when={props.subtitle}>
        {(subtitle) => <span class="min-w-0 truncate text-[13px] text-muted">{subtitle()}</span>}
      </Show>
      <Show when={props.children !== undefined}>
        <div class="shrink-0">{props.children?.()}</div>
      </Show>
      <div class="ml-auto shrink-0">
        <OverlayControls
          status={props.store.overlayStatus()}
          hotkeys={props.store.config().hotkeys}
          onToggleOverlay={() => void props.store.toggleOverlay()}
          onSetMode={(mode) => {
            void props.store.setOverlayMode(mode);
            if (mode === "edit") {
              props.onEditLayout();
            }
          }}
        />
      </div>
    </header>
  );
}
