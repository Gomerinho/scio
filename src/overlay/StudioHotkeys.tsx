import { createSignal, For, Show, type JSX } from "solid-js";

import { eventToHotkey } from "../shared/hotkeys";
import { t } from "../shared/i18n";
import { DEFAULT_CONFIG } from "../shared/ipc";
import type { HotkeyConfig } from "../shared/types";
import { StudioButton } from "./StudioButton";

type HotkeySlot = Exclude<keyof HotkeyConfig, "flashTimers">;

const SLOTS: readonly (readonly [HotkeySlot, string, string])[] = [
  ["toggleOverlay", "Afficher", "Afficher ou masquer l'overlay"],
  ["editLayout", "Déplacer", "Déplacer les widgets par-dessus le jeu"],
  ["interactiveUnlock", "Tout déplier", "Mode interactif : déplie tout, Échap reverrouille"],
];

function duplicatedSlots(hotkeys: HotkeyConfig): ReadonlySet<HotkeySlot> {
  const duplicated = new Set<HotkeySlot>();
  for (const [slot] of SLOTS) {
    if (SLOTS.some(([other]) => other !== slot && hotkeys[other].toLowerCase() === hotkeys[slot].toLowerCase())) { duplicated.add(slot); }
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
      type="button" title={t(props.title)} aria-invalid={props.duplicated}
      class="scio-hover inline-flex h-9 items-center rounded-sm border border-line px-3 font-semibold"
      classList={{ "bg-base-300 text-muted": props.capturing, "bg-panel": !props.capturing, "text-error": !props.capturing && props.duplicated }}
      onClick={() => { props.onBeginCapture(); }}
      onBlur={() => { if (props.capturing) { props.onCancel(); } }}
      onKeyDown={(event) => {
        if (!props.capturing) { return; }
        event.preventDefault();
        event.stopPropagation();
        if (event.key === "Escape") { props.onCancel(); return; }
        const combo = eventToHotkey(event);
        if (combo !== null) { props.onCapture(combo); }
      }}
    >
      {props.capturing ? t("Appuie…") : props.value}
    </button>
  );
}

export function HotkeysRow(props: { readonly hotkeys: HotkeyConfig; readonly onChange: (next: HotkeyConfig) => void }): JSX.Element {
  const [capturing, setCapturing] = createSignal<HotkeySlot | null>(null);
  const [draft, setDraft] = createSignal<HotkeyConfig | null>(null);
  const shown = (): HotkeyConfig => draft() ?? props.hotkeys;
  const duplicated = (): ReadonlySet<HotkeySlot> => duplicatedSlots(shown());

  const atDefaults = (): boolean => SLOTS.every(([slot]) => shown()[slot] === DEFAULT_CONFIG.hotkeys[slot]);

  const commit = (next: HotkeyConfig): void => {
    const clash = duplicatedSlots(next).size > 0;
    setDraft(clash ? next : null);
    if (!clash) { props.onChange(next); }
  };

  return (
    <section class="shrink-0 space-y-2">
      <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
        <h2 class="font-semibold">{t("Raccourcis")}</h2>
        <For each={SLOTS}>
          {([slot, label, title]) => (
            <span class="inline-flex items-center gap-2">
              <HotkeyButton
                value={shown()[slot]} title={title} capturing={capturing() === slot} duplicated={duplicated().has(slot)}
                onBeginCapture={() => { setCapturing(slot); }}
                onCapture={(combo) => { setCapturing(null); commit({ ...shown(), [slot]: combo }); }}
                onCancel={() => { setCapturing(null); }}
              />
              <span class="text-muted">{t(label)}</span>
            </span>
          )}
        </For>
        <StudioButton
          class="ml-auto" label={t("Réinitialiser les raccourcis")} disabled={atDefaults()}
          onClick={() => { setDraft(null); props.onChange({ ...DEFAULT_CONFIG.hotkeys, flashTimers: props.hotkeys.flashTimers }); }}
        />
      </div>
      <Show when={duplicated().size > 0}>
        <p class="text-error" role="alert">{t("Deux raccourcis sont identiques : choisis une autre combinaison, rien n'est enregistré.")}</p>
      </Show>
    </section>
  );
}
