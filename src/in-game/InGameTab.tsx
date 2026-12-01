import { Show, type JSX } from "solid-js";

import { OverlayGuide } from "../overlay/OverlayGuide";
import { OverlayView, type ItemAdvisorAiProps } from "../overlay/OverlayView";
import type { ScioStore } from "../shared/store";
import { InGameView } from "./InGameView";

export function overlayAiProps(store: ScioStore): ItemAdvisorAiProps {
  return {
    provider: store.config().ai.provider,
    prefsKey: store.aiPrefsKey(),
    envelope: store.aiMatchAdvice(),
    loading: store.aiLoading(),
    onRequest: () => { void store.requestAiMatchAdvice(); },
  };
}

export function InGameTab(props: { readonly store: ScioStore }): JSX.Element {
  const editing = (): boolean => props.store.overlayMode() === "edit";

  return (
    <div class="space-y-4">
      <Show
        when={editing() ? null : props.store.snapshot().inGame}
        fallback={
          <OverlayView
            state={props.store.snapshot().inGame}
            decision={props.store.decision()}
            ai={overlayAiProps(props.store)}
            config={props.store.config().overlay}
            mode={props.store.overlayMode()}
            hoveredWidget={null}
            isStandaloneWindow={false}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
            onRerollAugments={() => void props.store.rerollAugments()}
            onUpdateOverlayConfig={(overlay) => { void props.store.updateConfig({ ...props.store.config(), overlay }); }}
            onSetMode={(mode) => void props.store.setOverlayMode(mode)}
          />
        }
      >
        {(game) => (
          <InGameView
            game={game()}
            decision={props.store.decision()}
            ai={overlayAiProps(props.store)}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
            onRerollAugments={() => void props.store.rerollAugments()}
          />
        )}
      </Show>
      <Show when={!editing()}>
        <OverlayGuide />
      </Show>
    </div>
  );
}
