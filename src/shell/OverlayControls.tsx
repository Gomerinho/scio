import type { JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon, type IconName } from "../shared/Icon";
import type { HotkeyConfig, OverlayInteractionMode, OverlayStatus, OverlayVisibilityState } from "../shared/types";

const VISIBILITY_LABELS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "Overlay affiché",
  preview: "Overlay en aperçu",
  waitingForGameFocus: "Overlay en attente du jeu",
  hidden: "Overlay masqué",
};

function IconToggle(props: { readonly label: string; readonly icon: IconName; readonly active: boolean; readonly title: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-label={props.label}
      aria-pressed={props.active}
      title={props.title}
      class="grid size-8 place-items-center rounded-sm transition-colors"
      classList={{ "bg-base-content text-base-100": props.active, "text-muted hover:bg-panel hover:text-base-content": !props.active }}
      onClick={() => { props.onClick(); }}
    >
      <Icon name={props.icon} size={16} />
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
  const on = (): boolean => props.status.visibility !== "hidden";
  const waiting = (): boolean => props.status.visibility === "waitingForGameFocus";
  return (
    <div class="flex items-center gap-1">
      <button
        type="button"
        aria-label="Overlay en jeu"
        aria-pressed={on()}
        title={`Afficher ou masquer l'overlay (${props.hotkeys.toggleOverlay})${waiting() ? ". Le jeu doit être en fenêtré sans bordure." : ""}`}
        class="mr-2 inline-flex h-8 items-center gap-2 text-sm"
        onClick={() => { props.onToggleOverlay(); }}
      >
        <span class="relative h-4 w-7 shrink-0 rounded-full" classList={{ "bg-base-300": !on(), "bg-base-content": on() && !waiting(), "bg-warning": waiting() }}>
          <span class="absolute top-0.5 size-3 rounded-full transition-[left]" classList={{ "left-3.5 bg-base-100": on(), "left-0.5 bg-base-content": !on() }} />
        </span>
        {t(VISIBILITY_LABELS[props.status.visibility])}
      </button>
      <IconToggle
        label="Interactif"
        icon="pointer"
        active={mode() === "interactive"}
        title={`Interactif (${props.hotkeys.interactiveUnlock}) : déplie tous les widgets et active la saisie clavier. Échap pour reverrouiller.`}
        onClick={() => { props.onSetMode(mode() === "interactive" ? "locked" : "interactive"); }}
      />
      <IconToggle
        label="Disposer"
        icon="move"
        active={mode() === "edit"}
        title={`Disposer (${props.hotkeys.editLayout}) : déplacer, redimensionner et masquer les widgets de l'overlay.`}
        onClick={() => { props.onSetMode(mode() === "edit" ? "locked" : "edit"); }}
      />
    </div>
  );
}
