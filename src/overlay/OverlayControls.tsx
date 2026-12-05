import type { JSX } from "solid-js";

import { Icon, type IconName } from "../shared/Icon";
import type {
  HotkeyConfig,
  OverlayInteractionMode,
  OverlayStatus,
  OverlayVisibilityState,
} from "../shared/types";

const VISIBILITY_WORDS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "affiché",
  preview: "aperçu",
  waitingForGameFocus: "en attente",
  hidden: "masqué",
};

const VISIBILITY_LABELS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "Overlay affiché",
  preview: "Overlay en aperçu",
  waitingForGameFocus: "Overlay en attente du jeu (fenêtré sans bordure)",
  hidden: "Overlay masqué",
};

function IconToggle(props: {
  readonly label: string;
  readonly icon: IconName;
  readonly active: boolean;
  readonly title: string;
  readonly onClick: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      aria-label={props.label}
      aria-pressed={props.active}
      title={props.title}
      class="grid h-[34px] w-[34px] place-items-center rounded-[10px] border transition-colors"
      classList={{
        "border-base-content bg-base-content text-base-100": props.active,
        "border-line bg-panel text-base-content/70 hover:text-base-content": !props.active,
      }}
      onClick={() => { props.onClick(); }}
    >
      <Icon name={props.icon} size={14} />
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

  return (
    <div class="flex items-center gap-2">
      <button
        type="button"
        aria-label="Overlay en jeu"
        aria-pressed={on()}
        title={`${VISIBILITY_LABELS[props.status.visibility]} — afficher ou masquer`}
        class="inline-flex h-[34px] items-center gap-[9px] rounded-[10px] border border-line bg-panel pr-2 pl-2.5 text-[13px] font-semibold"
        onClick={() => { props.onToggleOverlay(); }}
      >
        <span class="relative h-[18px] w-[30px] shrink-0 rounded-full border border-frame bg-base-300">
          <span
            class="absolute top-[2px] h-3 w-3 rounded-full transition-[left]"
            classList={{
              "left-[13px]": on(),
              "left-[2px] bg-muted": !on(),
              "bg-base-content": on() && props.status.visibility !== "waitingForGameFocus",
              "bg-warning": props.status.visibility === "waitingForGameFocus",
            }}
          />
        </span>
        Overlay
        <span class="font-medium text-muted">{VISIBILITY_WORDS[props.status.visibility]}</span>
        <kbd class="scio-kbd">{props.hotkeys.toggleOverlay}</kbd>
      </button>
      <IconToggle
        label="Interactif"
        icon="pointer"
        active={mode() === "interactive"}
        title={`Interactif (${props.hotkeys.interactiveUnlock}) — déplie tous les widgets et active la saisie clavier. Échap pour reverrouiller.`}
        onClick={() => { props.onSetMode(mode() === "interactive" ? "locked" : "interactive"); }}
      />
      <IconToggle
        label="Disposer"
        icon="move"
        active={mode() === "edit"}
        title={`Disposer (${props.hotkeys.editLayout}) — déplacer, redimensionner et masquer les widgets de l'overlay.`}
        onClick={() => { props.onSetMode(mode() === "edit" ? "locked" : "edit"); }}
      />
    </div>
  );
}
