import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon, type IconName } from "../shared/Icon";
import type { HotkeyConfig, OverlayInteractionMode, OverlayStatus, OverlayVisibilityState } from "../shared/types";

const VISIBILITY_LABELS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "Overlay affiché",
  preview: "Overlay en aperçu",
  waitingForGameFocus: "Overlay en attente",
  hidden: "Overlay masqué",
};

export type OverlayContext = "studio" | "inGame" | null;

function ModeButton(props: { readonly label: string; readonly icon: IconName; readonly active: boolean; readonly title: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-pressed={props.active}
      title={props.title}
      class="scio-hover inline-flex h-9 items-center gap-2 rounded-sm border border-line px-3 font-semibold transition-colors"
      classList={{ "bg-selected": props.active, "text-muted hover:text-base-content": !props.active }}
      onClick={() => { props.onClick(); }}
    >
      <Icon name={props.icon} size={16} class={props.active ? "text-signal" : ""} />
      {props.label}
    </button>
  );
}

export function OverlayControls(props: {
  readonly context: OverlayContext;
  readonly status: OverlayStatus;
  readonly hotkeys: HotkeyConfig;
  readonly onToggleOverlay: () => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  const mode = (): OverlayInteractionMode => props.status.mode;
  const on = (): boolean => props.status.visibility !== "hidden";
  const waiting = (): boolean => props.status.visibility === "waitingForGameFocus";
  return (
    <div class="flex items-center gap-2">
      <Show when={props.context !== null}>
        <button
          type="button"
          aria-label={t("Overlay en jeu")}
          aria-pressed={on()}
          title={`Afficher ou masquer l'overlay (${props.hotkeys.toggleOverlay})${waiting() ? ". Le jeu doit être en fenêtré sans bordure." : ""}`}
          class="mr-2 inline-flex h-9 items-center gap-2"
          onClick={() => { props.onToggleOverlay(); }}
        >
          <span class="scio-toggle" data-on={on() ? "" : undefined} data-waiting={waiting() ? "" : undefined} />
          {t(VISIBILITY_LABELS[props.status.visibility])}
        </button>
      </Show>
      <Show when={props.context === "inGame" || mode() === "interactive"}>
        <ModeButton
          label={t("Interactif")}
          icon="pointer"
          active={mode() === "interactive"}
          title={`Interactif (${props.hotkeys.interactiveUnlock}) : déplie tous les widgets et active la saisie clavier. Échap pour reverrouiller.`}
          onClick={() => { props.onSetMode(mode() === "interactive" ? "locked" : "interactive"); }}
        />
      </Show>
      <Show when={props.context !== null || mode() === "edit"}>
        <ModeButton
          label={t(props.context === "inGame" ? "Disposer" : "Disposer en jeu")}
          icon="move"
          active={mode() === "edit"}
          title={`Disposer (${props.hotkeys.editLayout}) : déplacer, redimensionner et masquer les widgets de l'overlay.`}
          onClick={() => { props.onSetMode(mode() === "edit" ? "locked" : "edit"); }}
        />
      </Show>
    </div>
  );
}
