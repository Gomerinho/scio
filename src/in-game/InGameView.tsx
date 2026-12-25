import { createSignal, Show, type JSX } from "solid-js";

import { createMayhemState } from "../overlay/MayhemWidget";
import { OverlayView } from "../overlay/OverlayView";
import { t } from "../shared/i18n";
import { Tabs } from "../shared/SegmentedControl";
import { overlayAiProps, type OverlayAiProps, type ScioStore } from "../shared/store";
import type { InGameState, MatchDecision, WinRate } from "../shared/types";
import { AugmentsPane } from "./AugmentsPane";
import { GamePane } from "./GamePane";
import { LocalPortrait } from "./LocalPortrait";

interface InGameViewProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly error: string | null;
  readonly matchups: readonly WinRate[];
  readonly ai: OverlayAiProps;
  readonly overlayHidden: boolean;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
}

function InGameView(props: InGameViewProps): JSX.Element {
  const [pane, setPane] = createSignal<"game" | "augments">("game");
  const mayhem = createMayhemState(props);
  let tabs: HTMLElement | undefined;
  const showAugments = (): boolean => props.game.mayhem !== null && pane() === "augments";
  const augmentsLabel = (): string => (mayhem.offered().length > 0 ? t("Augments à choisir") : t("Augments"));
  return (
    <div>
      <LocalPortrait game={props.game} decision={props.decision} matchups={props.matchups} pickedAugments={mayhem.picked()} overlayHidden={props.overlayHidden} />
      <Show when={props.game.mayhem !== null}>
        <div ref={(el) => { tabs = el; }} class="mb-3 border-b border-line">
          <Tabs
            ariaLabel={t("Vue de la partie")} segments={[{ id: "game", label: t("Partie") }, { id: "augments", label: augmentsLabel() }]}
            value={pane()} onChange={(id) => { setPane(id); tabs?.closest("main")?.scrollTo({ top: 0 }); }}
          />
        </div>
      </Show>
      <Show when={showAugments()} fallback={<GamePane game={props.game} decision={props.decision} error={props.error} onSelectTargetItem={props.onSelectTargetItem} onSelectBuildPage={props.onSelectBuildPage} />}>
        <AugmentsPane game={props.game} decision={props.decision} mayhem={mayhem} ai={props.ai} />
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
            overlayHidden={props.store.overlayStatus().visibility === "hidden"}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
          />
        )}
      </Show>
    </div>
  );
}
