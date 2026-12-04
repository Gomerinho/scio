import { createSignal, For, Show, type JSX } from "solid-js";

import { eventToHotkey } from "../shared/hotkeys";
import { t } from "../shared/i18n";
import { DEFAULT_CONFIG } from "../shared/ipc";
import type { HotkeyConfig } from "../shared/types";

type HotkeySlot = Exclude<keyof HotkeyConfig, "flashTimers">;

const SLOTS: readonly (readonly [HotkeySlot, string, string])[] = [
  ["toggleOverlay", "affiche", "Afficher ou masquer l'overlay"],
  ["editLayout", "dispose en jeu", "Déplacer les widgets par-dessus le jeu"],
  ["interactiveUnlock", "déplie tout", "Mode interactif : déplie tout, Échap reverrouille"],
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

function HotkeyButton(props: {
  readonly value: string;
  readonly title: string;
  readonly capturing: boolean;
  readonly duplicated: boolean;
  readonly onBeginCapture: () => void;
  readonly onCapture: (combo: string) => void;
  readonly onCancel: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      title={t(props.title)}
      class="inline-flex h-7 items-center rounded-lg border border-b-2 bg-base-200 px-2.5 text-[12.5px] font-semibold tabular-nums"
      classList={{
        "border-base-content/40 text-base-content/70": props.capturing,
        "border-frame text-base-content": !props.capturing && !props.duplicated,
        "border-error text-error": !props.capturing && props.duplicated,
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
      {props.capturing ? t("Appuie…") : props.value}
    </button>
  );
}

export function HotkeysRow(props: {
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
    <div class="scio-panel flex flex-col gap-2 rounded-box px-4 py-2.5">
      <div class="flex flex-wrap items-center gap-x-2.5 gap-y-2">
        <h2 class="scio-label mr-1.5">{t("Raccourcis")}</h2>
        <For each={SLOTS}>
          {([slot, label, title]) => (
            <span class="inline-flex items-center gap-2">
              <HotkeyButton
                value={shown()[slot]}
                title={title}
                capturing={capturing() === slot}
                duplicated={duplicated().has(slot)}
                onBeginCapture={() => { setCapturing(slot); }}
                onCapture={(combo) => { setCapturing(null); commit({ ...shown(), [slot]: combo }); }}
                onCancel={() => { setCapturing(null); }}
              />
              <span class="text-[12.5px] text-base-content/70">{t(label)}</span>
            </span>
          )}
        </For>
        <button
          type="button"
          class="ml-auto h-7 text-xs font-semibold text-base-content/70 hover:text-base-content"
          onClick={() => { setDraft(null); props.onChange({ ...DEFAULT_CONFIG.hotkeys, flashTimers: props.hotkeys.flashTimers }); }}
        >
          {t("Par défaut")}
        </button>
      </div>
      <Show when={duplicated().size > 0}>
        <p class="text-xs text-error" role="alert">
          {t("Deux raccourcis sont identiques : choisis une autre combinaison, rien n'est enregistré.")}
        </p>
      </Show>
    </div>
  );
}
