import type { ScioStore } from "../shared/store";
import type {
  InGameState,
  MatchDecision,
  OverlayConfig,
  OverlayInteractionMode,
  OverlayWidget,
} from "../shared/types";
import type { ItemAdvisorAiProps } from "./ItemAdvisorWidget";

export function overlayAiProps(store: ScioStore): ItemAdvisorAiProps {
  return {
    provider: store.config().ai.provider,
    prefsKey: store.aiPrefsKey(),
    envelope: store.aiMatchAdvice(),
    loading: store.aiLoading(),
    onRequest: () => { void store.requestAiMatchAdvice(); },
  };
}

export interface OverlayViewProps {
  readonly state: InGameState | null;
  readonly decision: MatchDecision | null;
  readonly ai: ItemAdvisorAiProps;
  readonly config: OverlayConfig;
  readonly mode: OverlayInteractionMode;
  readonly hoveredWidget: OverlayWidget | null;
  readonly isStandaloneWindow: boolean;
  readonly onSelectTargetItem: (itemId: number | null) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
  readonly onUpdateOverlayConfig: (next: OverlayConfig) => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}
