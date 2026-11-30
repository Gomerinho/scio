import type { JSX } from "solid-js";

import type {
  HotkeyConfig,
  OverlayInteractionMode,
  OverlayStatus,
  OverlayVisibilityState,
} from "../shared/types";

const VISIBILITY_LABELS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "Overlay affiché",
  preview: "Overlay en aperçu",
  waitingForGameFocus: "Overlay en attente du jeu (fenêtré sans bordure)",
  hidden: "Overlay masqué",
};

function ControlButton(props: {
  readonly label: string;
  readonly hotkey: string;
  readonly active: boolean;
  readonly title: string;
  readonly onClick: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      title={props.title}
      class="flex items-center gap-1.5 rounded-sm px-2 py-1 text-xs font-semibold transition-colors"
      classList={{
        "bg-primary/15 text-primary ring-1 ring-primary/50": props.active,
        "text-base-content/75 hover:bg-base-content/5 hover:text-base-content": !props.active,
      }}
      onClick={() => { props.onClick(); }}
    >
      {props.label}
      <kbd class="scio-kbd">{props.hotkey}</kbd>
    </button>
  );
}

export function OverlayControls(props: {
  readonly status: OverlayStatus;
  readonly hotkeys: HotkeyConfig;
  readonly onToggleOverlay: () => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  const mode = (): OverlayInteractionMode => props.status.mode;
  const shown = (): boolean => props.status.visibility === "visible" || props.status.visibility === "preview";

  return (
    <div class="flex items-center gap-1">
      <span
        class="mr-1 h-2 w-2 rounded-full"
        classList={{
          "bg-success": props.status.visibility === "visible",
          "bg-info": props.status.visibility === "preview",
          "bg-warning": props.status.visibility === "waitingForGameFocus",
          "bg-base-content/30": props.status.visibility === "hidden",
        }}
        title={VISIBILITY_LABELS[props.status.visibility]}
      />
      <ControlButton
        label="Overlay"
        hotkey={props.hotkeys.toggleOverlay}
        active={shown()}
        title={`${VISIBILITY_LABELS[props.status.visibility]} — afficher ou masquer`}
        onClick={props.onToggleOverlay}
      />
      <ControlButton
        label="Interactif"
        hotkey={props.hotkeys.interactiveUnlock}
        active={mode() === "interactive"}
        title="Déplie tous les widgets et active la saisie clavier. Échap pour reverrouiller."
        onClick={() => { props.onSetMode(mode() === "interactive" ? "locked" : "interactive"); }}
      />
      <ControlButton
        label="Disposer"
        hotkey={props.hotkeys.editLayout}
        active={mode() === "edit"}
        title="Déplacer, redimensionner et masquer les widgets de l'overlay."
        onClick={() => { props.onSetMode(mode() === "edit" ? "locked" : "edit"); }}
      />
    </div>
  );
}
