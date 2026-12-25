import { For, Show, type JSX } from "solid-js";

import { ToggleRow } from "../settings/ToggleRow";
import { playObjectiveReminderTone } from "../shared/audio";
import { formatPercent, formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { ModeSwitch, SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { OverlayWidget } from "../shared/types";
import { StudioButton } from "./StudioButton";
import type { StudioLayout, StudioMode } from "./studio-preview";

const STUDIO_MODES: readonly Segment<StudioMode>[] = [
  { id: "normal", label: "Normal" }, { id: "interactive", label: "Interactif" }, { id: "combat", label: "Combat" },
];

export function StudioToolbar(props: {
  readonly aram: boolean;
  readonly mode: StudioMode;
  readonly atDefaults: boolean;
  readonly canUndoReset: boolean;
  readonly onUndoReset: () => void;
  readonly onAram: (aram: boolean) => void;
  readonly onMode: (mode: StudioMode) => void;
  readonly onReset: () => void;
}): JSX.Element {
  return (
    <div class="flex shrink-0 items-center gap-3">
      <ModeSwitch aram={props.aram} onChange={props.onAram} />
      <SegmentedControl ariaLabel={t("Aperçu")} segments={STUDIO_MODES} value={props.mode} onChange={props.onMode} />
      <Show
        when={props.canUndoReset}
        fallback={<StudioButton class="ml-auto" label={t("Réinitialiser les positions")} disabled={props.atDefaults} onClick={props.onReset} />}
      >
        <StudioButton class="ml-auto" label={t("Annuler la réinitialisation")} onClick={props.onUndoReset} />
      </Show>
    </div>
  );
}

function Slider(props: { readonly label: string; readonly value: number; readonly onInput: (value: number) => void; readonly onCommit: (value: number) => void }): JSX.Element {
  return (
    <label class="block">
      <span class="mb-2 flex items-center justify-between">
        {props.label}
        <b class="font-semibold">{formatPercent(props.value)}</b>
      </span>
      <input
        type="range" min="0.35" max="1" step="0.01" value={props.value} class="scio-range"
        onInput={(event) => { props.onInput(Number(event.currentTarget.value)); }}
        onChange={(event) => { props.onCommit(Number(event.currentTarget.value)); }}
      />
    </label>
  );
}

function WidgetRow(props: { readonly widget: OverlayWidget; readonly layout: StudioLayout; readonly selected: boolean; readonly onSelect: () => void }): JSX.Element {
  const on = (): boolean => props.layout.enabled(props.widget);
  return (
    <div class="-mx-2 flex h-8 items-center rounded-sm pr-2" classList={{ "bg-base-300": props.selected, "hover:bg-panel": !props.selected }}>
      <button type="button" aria-pressed={props.selected} class="h-full min-w-0 flex-1 truncate pl-2 text-left font-semibold" classList={{ "text-muted": !on() }} onClick={() => { props.onSelect(); }}>{formatWidgetLabel(props.widget)}</button>
      <input type="checkbox" class="scio-toggle" aria-label={formatWidgetLabel(props.widget)} checked={on()} onChange={(event) => { props.layout.toggle(props.widget, event.currentTarget.checked); }} />
    </div>
  );
}

function WidgetDetails(props: { readonly widget: OverlayWidget; readonly layout: StudioLayout }): JSX.Element {
  const current = (): ReturnType<StudioLayout["layoutFor"]> => props.layout.layoutFor(props.widget);
  return (
    <div class="space-y-3">
      <Slider
        label={t("Opacité")} value={current().opacity}
        onInput={(opacity) => { props.layout.draftLayout(props.widget, { ...current(), opacity }); }}
        onCommit={(opacity) => { props.layout.commitLayout(props.widget, { ...current(), opacity }); }}
      />
      <Show when={props.widget === "summoners"}>
        <ToggleRow
          label={t("Timers Flash au clavier")}
          sub={() => <><kbd class="scio-kbd">Alt+1</kbd> {t("à")} <kbd class="scio-kbd">Alt+5</kbd>, {t("de Top à Support")}</>}
          checked={props.layout.app().hotkeys.flashTimers}
          onChange={(flashTimers) => { const app = props.layout.app(); props.layout.saveApp({ ...app, hotkeys: { ...app.hotkeys, flashTimers } }); }}
        />
      </Show>
    </div>
  );
}

function DisplaySection(props: { readonly layout: StudioLayout }): JSX.Element {
  const saveOverlay = (patch: { readonly adaptiveHud?: boolean; readonly soundAlerts?: boolean }): void => {
    const app = props.layout.app();
    props.layout.saveApp({ ...app, overlay: { ...app.overlay, ...patch } });
  };
  return (
    <div class="space-y-3">
      <Slider label={t("Opacité globale")} value={props.layout.view().opacity} onInput={props.layout.draftOpacity} onCommit={props.layout.commitOpacity} />
      <ToggleRow
        label={t("Estomper en combat")}
        checked={props.layout.app().overlay.adaptiveHud}
        onChange={(adaptiveHud) => { saveOverlay({ adaptiveHud }); }}
      />
      <ToggleRow
        label={t("Bip avant un objectif")}
        sub={() => t("À 60, 30 et 10 s")}
        action={() => <StudioButton label={t("Tester")} onClick={() => { playObjectiveReminderTone("t30"); }} />}
        checked={props.layout.app().overlay.soundAlerts}
        onChange={(soundAlerts) => { saveOverlay({ soundAlerts }); }}
      />
    </div>
  );
}

export function StudioPanel(props: {
  readonly layout: StudioLayout;
  readonly list: readonly OverlayWidget[];
  readonly selected: OverlayWidget | null;
  readonly preview: (widget: OverlayWidget) => JSX.Element;
  readonly onSelect: (widget: OverlayWidget | null) => void;
}): JSX.Element {
  return (
    <aside aria-label={t("Widgets")} class="min-h-[436px] space-y-4">
      <div>
        <button
          type="button" aria-pressed={props.selected === null}
          class="-mx-2 block h-8 w-[calc(100%+16px)] rounded-sm px-2 text-left font-semibold"
          classList={{ "bg-base-300": props.selected === null, "hover:bg-panel": props.selected !== null }}
          onClick={() => { props.onSelect(null); }}
        >
          {t("Général")}
        </button>
        <For each={props.list}>
          {(widget) => <WidgetRow widget={widget} layout={props.layout} selected={props.selected === widget} onSelect={() => { props.onSelect(widget); }} />}
        </For>
      </div>
      <Show when={props.selected} keyed fallback={<DisplaySection layout={props.layout} />}>
        {(widget) => (
          <div class="space-y-3">
            <WidgetDetails widget={widget} layout={props.layout} />
            {props.preview(widget)}
          </div>
        )}
      </Show>
    </aside>
  );
}
