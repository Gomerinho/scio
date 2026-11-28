import { Show, type JSX } from "solid-js";

import type {
  HotkeyConfig,
  OverlayInteractionMode,
  OverlayStatus,
  OverlayVisibilityState,
} from "../shared/types";

const VISIBILITY_LABELS: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "Affiché",
  preview: "Aperçu / Édition",
  waitingForGameFocus: "En attente du focus LoL Borderless",
  hidden: "Masqué",
};

function StatusBadges(props: {
  readonly visibility: OverlayVisibilityState;
  readonly mode: OverlayInteractionMode;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-2 text-xs">
      <span class="font-semibold text-base-content/75">Overlay :</span>
      <span
        class="badge badge-sm"
        classList={{
          "badge-success": props.visibility === "visible",
          "badge-info": props.visibility === "preview",
          "badge-warning": props.visibility === "waitingForGameFocus",
          "badge-ghost": props.visibility === "hidden",
        }}
      >
        {VISIBILITY_LABELS[props.visibility]}
      </span>
      <Show when={props.mode !== "locked"}>
        <span
          class="badge badge-sm"
          classList={{
            "badge-accent": props.mode === "interactive",
            "badge-primary": props.mode === "edit",
          }}
        >
          {props.mode === "interactive" ? "Interactif" : "Édition"}
        </span>
      </Show>
    </div>
  );
}

export function OverlayControlBar(props: {
  readonly status: OverlayStatus;
  readonly mode: OverlayInteractionMode;
  readonly hotkeys: HotkeyConfig;
  readonly onToggleOverlay: () => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  const shown = (): boolean =>
    props.status.visibility === "visible" || props.status.visibility === "preview";

  return (
    <div class="border-b border-base-300 bg-base-200/70 px-4 py-2">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <StatusBadges visibility={props.status.visibility} mode={props.mode} />
        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="btn btn-xs"
            classList={{ "btn-secondary": shown(), "btn-outline": !shown() }}
            onClick={() => {
              props.onToggleOverlay();
            }}
          >
            {shown() ? "Masquer" : "Afficher"} l&apos;overlay ({props.hotkeys.toggleOverlay})
          </button>
          <button
            type="button"
            class="btn btn-xs"
            classList={{
              "btn-accent": props.mode === "interactive",
              "btn-outline": props.mode !== "interactive",
            }}
            onClick={() => {
              props.onSetMode(props.mode === "interactive" ? "locked" : "interactive");
            }}
          >
            Mode Interactif ({props.hotkeys.interactiveUnlock})
          </button>
          <button
            type="button"
            class="btn btn-xs"
            classList={{
              "btn-primary": props.mode === "edit",
              "btn-outline": props.mode !== "edit",
            }}
            onClick={() => {
              props.onSetMode(props.mode === "edit" ? "locked" : "edit");
            }}
          >
            Mode Édition ({props.hotkeys.editLayout})
          </button>
        </div>
      </div>

      <Show when={props.status.hotkeyError}>
        {(err) => (
          <div role="alert" class="alert alert-warning mt-2 py-1.5 text-xs">
            <span>{err()}</span>
          </div>
        )}
      </Show>
    </div>
  );
}
