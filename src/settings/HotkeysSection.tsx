import { createSignal, type JSX } from "solid-js";

import { eventToHotkey } from "../shared/hotkeys";
import { DEFAULT_CONFIG } from "../shared/ipc";
import type { HotkeyConfig } from "../shared/types";

type HotkeySlot = Exclude<keyof HotkeyConfig, "flashTimers">;

function HotkeyRow(props: {
  readonly label: string;
  readonly value: string;
  readonly capturing: boolean;
  readonly onBeginCapture: () => void;
  readonly onCapture: (combo: string) => void;
  readonly onCancel: () => void;
}): JSX.Element {
  return (
    <div class="flex items-center justify-between gap-2 text-xs">
      <span class="text-base-content/75">{props.label}</span>
      <button
        type="button"
        class="btn btn-xs min-w-28 tabular-nums"
        classList={{
          "btn-accent": props.capturing,
          "btn-outline": !props.capturing,
        }}
        onClick={() => {
          props.onBeginCapture();
        }}
        onBlur={() => {
          if (props.capturing) {
            props.onCancel();
          }
        }}
        onKeyDown={(event) => {
          if (!props.capturing) {
            return;
          }
          event.preventDefault();
          event.stopPropagation();
          if (event.key === "Escape") {
            props.onCancel();
            return;
          }
          const combo = eventToHotkey(event);
          if (combo !== null) {
            props.onCapture(combo);
          }
        }}
      >
        {props.capturing ? "Appuyez…" : props.value}
      </button>
    </div>
  );
}

function assignHotkeySlot(
  current: HotkeyConfig,
  slot: HotkeySlot,
  combo: string,
): HotkeyConfig {
  const prevValue = current[slot];
  const normalized = combo.toLowerCase();
  const resolveSlot = (key: HotkeySlot): string => {
    if (key === slot) {
      return combo;
    }
    return current[key].toLowerCase() === normalized ? prevValue : current[key];
  };
  return {
    ...current,
    toggleOverlay: resolveSlot("toggleOverlay"),
    editLayout: resolveSlot("editLayout"),
    interactiveUnlock: resolveSlot("interactiveUnlock"),
  };
}

export function HotkeysSection(props: {
  readonly hotkeys: HotkeyConfig;
  readonly onChange: (next: HotkeyConfig) => void;
}): JSX.Element {
  const [capturing, setCapturing] = createSignal<HotkeySlot | null>(null);

  const assign = (slot: HotkeySlot, combo: string): void => {
    setCapturing(null);
    props.onChange(assignHotkeySlot(props.hotkeys, slot, combo));
  };

  return (
    <div class="space-y-2 border-t border-base-300 pt-3">
      <div class="flex items-center justify-between">
        <span class="scio-label">
          Raccourcis globaux
        </span>
        <button
          type="button"
          class="btn btn-xs btn-ghost"
          onClick={() => {
            props.onChange(DEFAULT_CONFIG.hotkeys);
          }}
        >
          Par défaut
        </button>
      </div>
      <HotkeyRow
        label="Afficher / Masquer l'overlay"
        value={props.hotkeys.toggleOverlay}
        capturing={capturing() === "toggleOverlay"}
        onBeginCapture={() => {
          setCapturing("toggleOverlay");
        }}
        onCapture={(combo) => {
          assign("toggleOverlay", combo);
        }}
        onCancel={() => {
          setCapturing(null);
        }}
      />
      <HotkeyRow
        label="Mode Édition (positions / opacité)"
        value={props.hotkeys.editLayout}
        capturing={capturing() === "editLayout"}
        onBeginCapture={() => {
          setCapturing("editLayout");
        }}
        onCapture={(combo) => {
          assign("editLayout", combo);
        }}
        onCancel={() => {
          setCapturing(null);
        }}
      />
      <HotkeyRow
        label="Mode Interactif (clics ponctuels)"
        value={props.hotkeys.interactiveUnlock}
        capturing={capturing() === "interactiveUnlock"}
        onBeginCapture={() => {
          setCapturing("interactiveUnlock");
        }}
        onCapture={(combo) => {
          assign("interactiveUnlock", combo);
        }}
        onCancel={() => {
          setCapturing(null);
        }}
      />
      <label class="label cursor-pointer justify-start gap-2.5 p-0">
        <input
          type="checkbox"
          class="checkbox checkbox-xs checkbox-primary"
          checked={props.hotkeys.flashTimers}
          onChange={(event) => { props.onChange({ ...props.hotkeys, flashTimers: event.currentTarget.checked }); }}
        />
        <span class="text-xs text-base-content/75">Alt+1 à Alt+5 en partie : lancer le timer Flash ennemi (Top à Support)</span>
      </label>
    </div>
  );
}
