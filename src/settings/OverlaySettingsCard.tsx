import type { JSX } from "solid-js";

import { playObjectiveReminderTone } from "../shared/audio";
import { t } from "../shared/i18n";
import { withGlobalOpacity } from "../shared/overlay-layout";
import type { AppConfig } from "../shared/types";
import { Section } from "./Section";
import { ToggleRow } from "./ToggleRow";
import { WidgetLayoutSection } from "./WidgetLayoutSection";

export function OverlaySettingsCard(props: {
  readonly config: AppConfig;
  readonly onSave: (next: AppConfig) => void;
}): JSX.Element {
  const saveOverlay = (patch: Partial<AppConfig["overlay"]>): void => {
    props.onSave({ ...props.config, overlay: { ...props.config.overlay, ...patch } });
  };

  return (
    <Section title={t("Overlay & Affichage")}>
      {() => (
        <>
          <label class="flex flex-col gap-1.5">
            <span class="text-xs text-base-content/70 tabular-nums">
              Opacité globale overlay ({Math.round(props.config.overlay.opacity * 100)} %)
            </span>
            <input
              type="range"
              min="0.35"
              max="1"
              step="0.01"
              value={props.config.overlay.opacity}
              class="range range-xs range-primary"
              onInput={(event) => {
                props.onSave({
                  ...props.config,
                  overlay: withGlobalOpacity(props.config.overlay, Number(event.currentTarget.value)),
                });
              }}
            />
          </label>
          <WidgetLayoutSection config={props.config} onSave={props.onSave} />
          <ToggleRow
            label={t("HUD adaptatif (atténue les widgets secondaires en combat)")}
            checked={props.config.overlay.adaptiveHud}
            onChange={(adaptiveHud) => { saveOverlay({ adaptiveHud }); }}
          />
          <div class="flex items-center gap-2">
            <div class="flex-1">
              <ToggleRow
                label={t("Alertes sonores timers (60s / 30s / 10s)")}
                checked={props.config.overlay.soundAlerts}
                onChange={(soundAlerts) => { saveOverlay({ soundAlerts }); }}
              />
            </div>
            <button type="button" class="btn btn-xs btn-ghost" onClick={() => { playObjectiveReminderTone("t30"); }}>
              {t("Tester")}
            </button>
          </div>
        </>
      )}
    </Section>
  );
}
