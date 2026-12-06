import { For, Show, type JSX } from "solid-js";

import { FieldRow } from "../settings/ToggleRow";
import { playObjectiveReminderTone } from "../shared/audio";
import { formatPercent, formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ModeSwitch, SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { OverlayWidget, WidgetLayout } from "../shared/types";
import { type HudZone, positionWords, widgetHint } from "./studio-hud";
import type { StudioLayout, StudioMode } from "./studio-preview";

const STUDIO_MODES: readonly Segment<StudioMode>[] = [
  { id: "normal", label: "Normal" }, { id: "interactive", label: "Interactif" }, { id: "combat", label: "Combat" },
];

function coord(value: number): string {
  return `${value.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 })}\u202F%`;
}

function LinkButton(props: { readonly label: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button
      type="button"
      class="inline-flex h-7 shrink-0 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content"
      onClick={() => { props.onClick(); }}
    >
      <Icon name="reroll" size={14} />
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
    <div class="flex min-w-0 items-center gap-2.5">
      <ModeSwitch aram={props.aram} onChange={props.onAram} />
      <SegmentedControl ariaLabel={t("Aperçu")} segments={STUDIO_MODES} value={props.mode} dense onChange={props.onMode} />
      <span class="min-w-0 flex-1 truncate text-[12.5px] text-muted" title={props.note}>{props.note}</span>
      <LinkButton label={t("Positions par défaut")} onClick={props.onReset} />
    </div>
  );
}

export function StudioHint(props: {
  readonly widget: OverlayWidget | null;
  readonly layoutFor: (widget: OverlayWidget) => WidgetLayout;
  readonly warningsFor: (widget: OverlayWidget) => readonly HudZone[];
  readonly onReset: (widget: OverlayWidget) => void;
}): JSX.Element {
  return (
    <div class="scio-panel flex flex-col gap-2 rounded-box px-4 py-3">
      <Show
        when={props.widget}
        fallback={<p class="text-[12.5px] leading-normal text-base-content/70">{t("Clique un widget pour voir à quoi il sert. Glisse-le pour le déplacer : il s'arrête au bord de l'écran. En jeu, survole-le pour ses détails.")}</p>}
      >
        {(widget) => (
          <>
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
              <b class="font-display text-[15px] font-bold whitespace-nowrap">{formatWidgetLabel(widget())}</b>
              <span class="text-xs text-muted tabular-nums">
                {positionWords(props.layoutFor(widget()))} · x {coord(props.layoutFor(widget()).x)} · y {coord(props.layoutFor(widget()).y)}
              </span>
              <span class="ml-auto"><LinkButton label={t("Remettre à sa place")} onClick={() => { props.onReset(widget()); }} /></span>
            </div>
            <p class="text-[12.5px] leading-normal text-base-content/70">{widgetHint(widget())}</p>
            <For each={props.warningsFor(widget())}>
              {(zone) => (
                <p class="flex items-start gap-1.5 text-[12.5px] leading-snug font-semibold text-warning">
                  <Icon name="alert" size={15} class="mt-px" />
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

export function Slider(props: {
  readonly label: string;
  readonly value: number;
  readonly onInput: (value: number) => void;
  readonly onCommit: (value: number) => void;
}): JSX.Element {
  return (
    <label class="flex flex-col gap-1.5">
      <span class="flex items-center justify-between text-[12.5px] text-base-content/70">
        {props.label}
        <b class="font-semibold text-base-content tabular-nums">{formatPercent(props.value)}</b>
      </span>
      <input
        type="range"
        min="0.35"
        max="1"
        step="0.01"
        value={props.value}
        class="range range-xs"
        onInput={(event) => { props.onInput(Number(event.currentTarget.value)); }}
        onChange={(event) => { props.onCommit(Number(event.currentTarget.value)); }}
      />
    </label>
  );
}

function SwitchRow(props: {
  readonly label: () => JSX.Element;
  readonly sub: () => JSX.Element;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
}): JSX.Element {
  return (
    <FieldRow label={props.label} sub={props.sub}>
      {() => (
        <input
          type="checkbox"
          class="toggle toggle-sm"
          checked={props.checked}
          onChange={(event) => { props.onChange(event.currentTarget.checked); }}
        />
      )}
    </FieldRow>
  );
}

function WidgetRow(props: {
  readonly widget: OverlayWidget;
  readonly layout: StudioLayout;
  readonly selected: boolean;
  readonly onSelect: () => void;
}): JSX.Element {
  const on = (): boolean => props.layout.enabled(props.widget);
  return (
    <div
      class="-mx-2 flex min-h-10 items-center gap-2.5 rounded-lg px-2 py-1"
      classList={{ "bg-base-200 ring-1 ring-line ring-inset": props.selected, "hover:bg-base-content/[0.03]": !props.selected }}
    >
      <button type="button" class="min-w-0 flex-1 text-left" onClick={() => { props.onSelect(); }}>
        <span class="block text-[13px] font-semibold" classList={{ "text-muted": !on() }}>
          {formatWidgetLabel(props.widget)}
        </span>
        <span class="block text-xs text-muted">{on() ? positionWords(props.layout.layoutFor(props.widget)) : t("Masqué")}</span>
      </button>
      <span class="text-xs text-base-content/70 tabular-nums">{on() ? formatPercent(props.layout.layoutFor(props.widget).opacity) : ""}</span>
      <input
        type="checkbox"
        class="toggle toggle-sm"
        aria-label={formatWidgetLabel(props.widget)}
        checked={on()}
        onChange={(event) => { props.layout.toggle(props.widget, event.currentTarget.checked); }}
      />
    </div>
  );
}

function WidgetDetails(props: { readonly widget: OverlayWidget; readonly layout: StudioLayout }): JSX.Element {
  const current = (): ReturnType<StudioLayout["layoutFor"]> => props.layout.layoutFor(props.widget);
  return (
    <div class="flex flex-col gap-3 pt-1 pb-2">
      <Slider
        label={t("Opacité")}
        value={current().opacity}
        onInput={(opacity) => { props.layout.draftLayout(props.widget, { ...current(), opacity }); }}
        onCommit={(opacity) => { props.layout.commitLayout(props.widget, { ...current(), opacity }); }}
      />
      <Show when={props.widget === "summoners"}>
        <SwitchRow
          label={() => t("Timers Flash au clavier")}
          sub={() => <><kbd class="scio-kbd">Alt+1</kbd> {t("à")} <kbd class="scio-kbd">Alt+5</kbd>, {t("de Top à Support")}</>}
          checked={props.layout.app().hotkeys.flashTimers}
          onChange={(flashTimers) => {
            const app = props.layout.app();
            props.layout.saveApp({ ...app, hotkeys: { ...app.hotkeys, flashTimers } });
          }}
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
    <section class="flex flex-col gap-3 px-4 py-3.5">
      <h2 class="scio-label">{t("Affichage")}</h2>
      <Slider label={t("Opacité globale")} value={props.layout.view().opacity} onInput={props.layout.draftOpacity} onCommit={props.layout.commitOpacity} />
      <SwitchRow
        label={() => t("HUD adaptatif")}
        sub={() => t("En combat, les widgets secondaires passent à 50 %.")}
        checked={props.layout.app().overlay.adaptiveHud}
        onChange={(adaptiveHud) => { saveOverlay({ adaptiveHud }); }}
      />
      <SwitchRow
        label={() => (
          <>
            {t("Alertes sonores")}
            <button
              type="button"
              class="inline-flex h-7 items-center gap-1 text-xs font-semibold text-base-content/70 hover:text-base-content"
              onClick={() => { playObjectiveReminderTone("t30"); }}
            >
              <Icon name="play" size={12} />
              {t("Tester")}
            </button>
          </>
        )}
        sub={() => t("Bip à 60, 30 et 10 s avant un objectif.")}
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
    <aside class="scio-panel overflow-hidden rounded-box">
      <section class="flex flex-col gap-3 border-b border-line px-4 py-3.5">
        <h2 class="scio-label">
          {t("Widgets")} · {props.layout.aram() ? "ARAM" : t("Faille")}
        </h2>
        <div class="flex flex-col gap-0.5">
          <For each={props.list}>
            {(widget) => (
              <>
                <WidgetRow widget={widget} layout={props.layout} selected={props.selected === widget} onSelect={() => { props.onSelect(widget); }} />
                <Show when={props.selected === widget && props.layout.enabled(widget)}>
                  <WidgetDetails widget={widget} layout={props.layout} />
                </Show>
              </>
            )}
          </For>
        </div>
      </section>
      <DisplaySection layout={props.layout} />
    </aside>
  );
}
