import { For, Show, type JSX } from "solid-js";

import { formatWidgetLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { ModeSwitch } from "../shared/LayoutControls";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { OverlayWidget, WidgetLayout } from "../shared/types";
import { type HudZone, positionWords, widgetHint } from "./studio-hud";
import type { StudioMode } from "./studio-preview";

const MODES: readonly Segment<StudioMode>[] = [
  { id: "normal", label: "Normal" },
  { id: "interactive", label: "Interactif" },
  { id: "combat", label: "Combat" },
];

function coord(value: number): string {
  return `${value.toLocaleString("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} %`;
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
      <SegmentedControl ariaLabel={t("Aperçu")} segments={MODES} value={props.mode} dense onChange={props.onMode} />
      <span class="min-w-0 flex-1 truncate text-[12.5px] text-muted" title={props.note}>{props.note}</span>
      <LinkButton label={t("Positions par défaut")} onClick={props.onReset} />
    </div>
  );
}

function SelectedHint(props: {
  readonly widget: OverlayWidget;
  readonly layout: WidgetLayout;
  readonly warnings: readonly HudZone[];
  readonly onReset: () => void;
}): JSX.Element {
  return (
    <>
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
        <b class="font-display text-[15px] font-bold whitespace-nowrap">{formatWidgetLabel(props.widget)}</b>
        <span class="text-xs text-muted tabular-nums">
          {positionWords(props.layout)} · x {coord(props.layout.x)} · y {coord(props.layout.y)}
        </span>
        <span class="ml-auto">
          <LinkButton label={t("Remettre à sa place")} onClick={props.onReset} />
        </span>
      </div>
      <p class="text-[12.5px] leading-normal text-base-content/70">{widgetHint(props.widget)}</p>
      <For each={props.warnings}>
        {(zone) => (
          <p class="flex items-start gap-1.5 text-[12.5px] leading-snug font-semibold text-warning">
            <Icon name="alert" size={15} class="mt-px" />
            {t(zone.warning ?? "")} : {t("déplace-le.")}
          </p>
        )}
      </For>
    </>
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
        fallback={
          <p class="text-[12.5px] leading-normal text-base-content/70">
            {t("Clique un widget pour voir à quoi il sert. Glisse-le pour le déplacer : il s'arrête au bord de l'écran. En jeu, survole-le pour ses détails.")}
          </p>
        }
      >
        {(widget) => (
          <SelectedHint
            widget={widget()}
            layout={props.layoutFor(widget())}
            warnings={props.warningsFor(widget())}
            onReset={() => { props.onReset(widget()); }}
          />
        )}
      </Show>
    </div>
  );
}
