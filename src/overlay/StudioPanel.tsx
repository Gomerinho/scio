import { For, Show, type JSX } from "solid-js";

import { ToggleRow } from "../settings/ToggleRow";
import { playObjectiveReminderTone } from "../shared/audio";
import { formatPercent, formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ModeSwitch, SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { OverlayWidget } from "../shared/types";
import { type HudZone, widgetHint } from "./frame-bounds";
import type { StudioLayout, StudioMode } from "./studio-preview";

const STUDIO_MODES: readonly Segment<StudioMode>[] = [
  { id: "normal", label: "Normal" }, { id: "interactive", label: "Interactif" }, { id: "combat", label: "Combat" },
];

function LinkButton(props: { readonly label: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button type="button" class="shrink-0 font-semibold text-muted hover:text-base-content" onClick={() => { props.onClick(); }}>
      {props.label}
    </button>
  );
}

export function StudioToolbar(props: {
  readonly aram: boolean;
  readonly mode: StudioMode;
  readonly note: string;
  readonly onAram: (aram: boolean) => void;
  readonly onMode: (mode: StudioMode) => void;
  readonly onReset: () => void;
}): JSX.Element {
  return (
    <div class="flex min-w-0 items-center gap-3">
      <ModeSwitch aram={props.aram} onChange={props.onAram} />
      <SegmentedControl ariaLabel={t("Aperçu")} segments={STUDIO_MODES} value={props.mode} onChange={props.onMode} />
      <span class="min-w-0 flex-1 truncate text-muted" title={props.note}>{props.note}</span>
      <LinkButton label={t("Positions par défaut")} onClick={props.onReset} />
    </div>
  );
}

export function StudioHint(props: {
  readonly widget: OverlayWidget | null;
  readonly warningsFor: (widget: OverlayWidget) => readonly HudZone[];
  readonly onReset: (widget: OverlayWidget) => void;
}): JSX.Element {
  return (
    <div class="min-h-[72px] space-y-1">
      <Show when={props.widget} fallback={<p class="text-muted">{t("Glisse un widget pour le déplacer.")}</p>}>
        {(widget) => (
          <>
            <div class="flex items-baseline justify-between gap-3">
              <h2 class="text-lg font-semibold">{formatWidgetLabel(widget())}</h2>
              <LinkButton label={t("Remettre à sa place")} onClick={() => { props.onReset(widget()); }} />
            </div>
            <p class="max-w-[72ch] text-muted">{widgetHint(widget())}</p>
            <For each={props.warningsFor(widget())}>
              {(zone) => (
                <p class="flex items-center gap-2 font-semibold text-warning">
                  <Icon name="alert" size={16} />
                  {t(zone.warning ?? "")} : {t("déplace-le.")}
                </p>
              )}
            </For>
          </>
        )}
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
    <div class="-mx-2 flex items-center rounded-sm pr-2" classList={{ "bg-base-300": props.selected, "hover:bg-panel": !props.selected }}>
      <button type="button" class="min-w-0 flex-1 py-2 pl-2 text-left font-semibold" classList={{ "text-muted": !on() }} onClick={() => { props.onSelect(); }}>{formatWidgetLabel(props.widget)}</button>
      <input type="checkbox" class="scio-toggle" aria-label={formatWidgetLabel(props.widget)} checked={on()} onChange={(event) => { props.layout.toggle(props.widget, event.currentTarget.checked); }} />
    </div>
  );
}

function WidgetDetails(props: { readonly widget: OverlayWidget; readonly layout: StudioLayout }): JSX.Element {
  const current = (): ReturnType<StudioLayout["layoutFor"]> => props.layout.layoutFor(props.widget);
  return (
    <div class="space-y-4 pt-2 pb-4">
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
    <section class="space-y-4">
      <h2 class="text-lg font-semibold">{t("Affichage")}</h2>
      <Slider label={t("Opacité globale")} value={props.layout.view().opacity} onInput={props.layout.draftOpacity} onCommit={props.layout.commitOpacity} />
      <ToggleRow
        label={t("Estomper en combat")}
        checked={props.layout.app().overlay.adaptiveHud}
        onChange={(adaptiveHud) => { saveOverlay({ adaptiveHud }); }}
      />
      <ToggleRow
        label={t("Bip avant un objectif")}
        sub={() => t("À 60, 30 et 10 s")}
        action={() => <LinkButton label={t("Tester")} onClick={() => { playObjectiveReminderTone("t30"); }} />}
        checked={props.layout.app().overlay.soundAlerts}
        onChange={(soundAlerts) => { saveOverlay({ soundAlerts }); }}
      />
    </section>
  );
}

export function StudioPanel(props: {
  readonly layout: StudioLayout;
  readonly list: readonly OverlayWidget[];
  readonly selected: OverlayWidget | null;
  readonly onSelect: (widget: OverlayWidget) => void;
}): JSX.Element {
  return (
    <aside class="space-y-12">
      <section>
        <h2 class="mb-3 text-lg font-semibold">{t("Widgets")}</h2>
        <div class="space-y-1">
          <For each={props.list}>
            {(widget) => (
              <>
                <WidgetRow widget={widget} layout={props.layout} selected={props.selected === widget} onSelect={() => { props.onSelect(widget); }} />
                <Show when={props.selected === widget && props.layout.enabled(widget)}><WidgetDetails widget={widget} layout={props.layout} /></Show>
              </>
            )}
          </For>
        </div>
      </section>
      <DisplaySection layout={props.layout} />
    </aside>
  );
}
