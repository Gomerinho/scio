import { createSignal, Show, type JSX } from "solid-js";

import { AugmentCard } from "../explorer/AugmentCard";
import { createAugmentRanking, MayhemWidget } from "../overlay/MayhemWidget";
import { OverlayView } from "../overlay/OverlayView";
import { t } from "../shared/i18n";
import { Tabs } from "../shared/SegmentedControl";
import { overlayAiProps, type OverlayAiProps, type ScioStore } from "../shared/store";
import type { InGameState, MatchDecision, WinRate } from "../shared/types";
import { GamePane } from "./GamePane";
import { LocalPortrait } from "./LocalPortrait";

interface InGameViewProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly error: string | null;
  readonly matchups: readonly WinRate[];
  readonly ai: OverlayAiProps;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
}

function InGameView(props: InGameViewProps): JSX.Element {
  const [pane, setPane] = createSignal<"game" | "augments">("game");
  let tabs: HTMLElement | undefined;
  const showAugments = (): boolean => props.game.mayhem !== null && pane() === "augments";
  const ranking = createAugmentRanking(() => props.game);
  return (
    <div class="space-y-8">
      <LocalPortrait game={props.game} />
      <Show when={props.game.mayhem !== null}>
        <div ref={(el) => { tabs = el; }} class="border-b border-line">
          <Tabs
            ariaLabel={t("Vue de la partie")} segments={[{ id: "game", label: t("Partie") }, { id: "augments", label: t("Augments") }]}
            value={pane()} onChange={(id) => { setPane(id); tabs?.closest("main")?.scrollTo({ top: 0 }); }}
          />
        </div>
      </Show>
      <Show
        when={!showAugments()}
        fallback={
          <>
            <Show when={props.game.aramModifiers !== null}>
              <section>
                <h2 class="mb-4 text-title">{t("Tes augments proposés")}</h2>
                <div class="scio-overlay">
                  <MayhemWidget game={props.game} decision={props.decision} aiProvider={props.ai.provider} aiPrefsKey={props.ai.prefsKey} interactive badges={false} expanded showTopAugments={false} onRerollAugments={props.onRerollAugments} />
                </div>
              </section>
            </Show>
            <Show when={ranking().length > 0}><AugmentCard augments={ranking()} full /></Show>
          </>
        }
      >
        <GamePane game={props.game} decision={props.decision} error={props.error} matchups={props.matchups} onSelectTargetItem={props.onSelectTargetItem} onSelectBuildPage={props.onSelectBuildPage} />
      </Show>
    </div>
  );
}

export function InGameTab(props: { readonly store: ScioStore; readonly matchups: readonly WinRate[] }): JSX.Element {
  const editing = (): boolean => props.store.overlayMode() === "edit";
  return (
    <div class="h-full">
      <Show
        when={editing() ? null : props.store.snapshot().inGame}
        fallback={
          <OverlayView
            state={props.store.snapshot().inGame} decision={props.store.decision()} ai={overlayAiProps(props.store)}
            config={props.store.config().overlay} mode={props.store.overlayMode()} hoveredWidget={null} isStandaloneWindow={false}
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
            game={game()} decision={props.store.decision()} error={props.store.buildError()} matchups={props.matchups} ai={overlayAiProps(props.store)}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
            onRerollAugments={() => void props.store.rerollAugments()}
          />
        )}
      </Show>
    </div>
  );
}
