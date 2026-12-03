import { createSignal, For, Show, type JSX } from "solid-js";

import { eventToHotkey } from "../shared/hotkeys";
import { t } from "../shared/i18n";
import { DEFAULT_CONFIG } from "../shared/ipc";
import type { HotkeyConfig } from "../shared/types";
import { Section } from "./Section";
import { ToggleRow } from "./ToggleRow";

type HotkeySlot = Exclude<keyof HotkeyConfig, "flashTimers">;

const SLOTS: readonly (readonly [HotkeySlot, string])[] = [
  ["toggleOverlay", "Afficher / Masquer l'overlay"],
  ["editLayout", "Mode Édition (positions / opacité)"],
  ["interactiveUnlock", "Mode Interactif (clics ponctuels)"],
];

function duplicatedSlots(hotkeys: HotkeyConfig): ReadonlySet<HotkeySlot> {
  const duplicated = new Set<HotkeySlot>();
  for (const [slot] of SLOTS) {
    if (SLOTS.some(([other]) => other !== slot && hotkeys[other].toLowerCase() === hotkeys[slot].toLowerCase())) {
      duplicated.add(slot);
    }
  }
  return duplicated;
}

function HotkeyRow(props: {
  readonly label: string;
  readonly value: string;
  readonly capturing: boolean;
  readonly duplicated: boolean;
  readonly onBeginCapture: () => void;
  readonly onCapture: (combo: string) => void;
  readonly onCancel: () => void;
}): JSX.Element {
  return (
    <div class="flex items-center justify-between gap-2 text-[13px]">
      <span class="text-base-content/85">{props.label}</span>
      <button
        type="button"
        class="btn btn-sm min-w-28 tabular-nums"
        classList={{
          "btn-accent": props.capturing,
          "btn-outline": !props.capturing && !props.duplicated,
          "btn-outline border-error text-error": !props.capturing && props.duplicated,
        }}
        aria-invalid={props.duplicated}
        onClick={() => { props.onBeginCapture(); }}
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
        {props.capturing ? t("Appuyez…") : props.value}
      </button>
    </div>
  );
}

export function HotkeysSection(props: {
  readonly hotkeys: HotkeyConfig;
  readonly onChange: (next: HotkeyConfig) => void;
}): JSX.Element {
  const [capturing, setCapturing] = createSignal<HotkeySlot | null>(null);
  const [draft, setDraft] = createSignal<HotkeyConfig | null>(null);
  const shown = (): HotkeyConfig => draft() ?? props.hotkeys;
  const duplicated = (): ReadonlySet<HotkeySlot> => duplicatedSlots(shown());

  const commit = (next: HotkeyConfig): void => {
    const clash = duplicatedSlots(next).size > 0;
    setDraft(clash ? next : null);
    if (!clash) {
      props.onChange(next);
    }
  };

  return (
    <Section
      title={t("Raccourcis globaux")}
      aside={() => (
        <button type="button" class="btn btn-xs btn-ghost" onClick={() => { setDraft(null); props.onChange(DEFAULT_CONFIG.hotkeys); }}>
          {t("Par défaut")}
        </button>
      )}
    >
      {() => (
        <>
          <For each={SLOTS}>
            {([slot, label]) => (
              <HotkeyRow
                label={label}
                value={shown()[slot]}
                capturing={capturing() === slot}
                duplicated={duplicated().has(slot)}
                onBeginCapture={() => { setCapturing(slot); }}
                onCapture={(combo) => { setCapturing(null); commit({ ...shown(), [slot]: combo }); }}
                onCancel={() => { setCapturing(null); }}
              />
            )}
          </For>
          <Show when={duplicated().size > 0}>
            <p class="flex items-center gap-1.5 text-xs text-error" role="alert">
              {t("Deux raccourcis sont identiques : choisis une autre combinaison, rien n'est enregistré.")}
            </p>
          </Show>
          <ToggleRow
            label={t("Alt+1 à Alt+5 en partie : timer Flash ennemi (Top à Support)")}
            checked={props.hotkeys.flashTimers}
            onChange={(flashTimers) => { props.onChange({ ...props.hotkeys, flashTimers }); }}
          />
        </>
      )}
    </Section>
  );
}
