import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { OverlayWidget } from "../shared/types";
import { widgetHint } from "./frame-bounds";
import { StudioButton } from "./StudioButton";

export function StudioHint(props: {
  readonly widget: OverlayWidget | null;
  readonly collision: string;
  readonly note: string;
  readonly atDefaults: boolean;
  readonly onReset: (widget: OverlayWidget) => void;
}): JSX.Element {
  const hint = (): string => props.note || (props.widget === null ? t("Glisse un widget pour le déplacer.") : widgetHint(props.widget));
  return (
    <div class="flex min-h-[60px] shrink-0 items-start gap-4">
      <Show when={props.collision} fallback={<p class="min-w-0 flex-1 text-muted">{hint()}</p>}>
        {(collision) => (
          <p class="flex min-w-0 flex-1 gap-2 font-semibold text-warning" role="status">
            <Icon name="alert" size={16} class="h-5" />
            {collision()}
          </p>
        )}
      </Show>
      <Show when={props.widget}>
        {(widget) => <StudioButton label={t("Remettre à sa place")} disabled={props.atDefaults} onClick={() => { props.onReset(widget()); }} />}
      </Show>
    </div>
  );
}
