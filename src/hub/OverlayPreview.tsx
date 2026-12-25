import type { JSX } from "solid-js";

import { StudioCanvas } from "../overlay/StudioCanvas";
import { createStudioLayout } from "../overlay/studio-layout";
import { createStudioPreview } from "../overlay/studio-preview";
import type { OverlayViewProps } from "../overlay/WidgetContent";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";

const noop = (): void => {};

export function OverlayPreview(props: { readonly store: ScioStore; readonly onOpen: () => void }): JSX.Element {
  const layout = createStudioLayout(props);
  const preview = createStudioPreview(layout);
  const viewProps = (): OverlayViewProps => ({
    state: preview.game(), decision: preview.decision(),
    ai: { provider: "off", prefsKey: "", envelope: null, loading: false, onRequest: noop },
    config: layout.view(), mode: "locked", hoveredWidget: null, isStandaloneWindow: false,
    onSelectTargetItem: noop, onSelectBuildPage: noop, onRerollAugments: noop, onUpdateOverlayConfig: noop, onSetMode: noop,
  });
  return (
    <div class="relative">
      <div inert>
        <StudioCanvas
          aram={layout.aram()} game={preview.game()} viewProps={viewProps()} widgets={preview.shown()} placed={preview.placed}
          quietFor={preview.quietFor} fillFor={preview.fillFor} expanded={false} selected={null} hits={new Set()}
          onSelect={noop} onSize={preview.setSize} onBox={preview.setBox} onDrag={noop}
        />
      </div>
      <button
        type="button" class="absolute inset-0 rounded-sm hover:ring-1 hover:ring-frame"
        aria-label={t("Disposer l'overlay")} title={t("Disposer l'overlay")} onClick={() => { props.onOpen(); }}
      />
    </div>
  );
}
