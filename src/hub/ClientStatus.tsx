import { Show, type JSX } from "solid-js";

import { formatEloLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import type { OverlayVisibilityState } from "../shared/types";

const OVERLAY_STATES: Readonly<Record<OverlayVisibilityState, string>> = {
  visible: "affiché", preview: "en aperçu", waitingForGameFocus: "en attente du jeu", hidden: "masqué",
};

export function ClientStatus(props: { readonly store: ScioStore }): JSX.Element {
  const connected = (): boolean => props.store.snapshot().phase !== "idle";
  return (
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-b border-line pb-3">
      <span class="flex items-center gap-2 font-semibold" role="status">
        <span class="size-2 rounded-full" classList={{ "bg-success": connected(), "border border-muted": !connected() }} />
        {connected() ? t("Client LoL connecté") : t("Client LoL non détecté")}
      </span>
      <Show when={props.store.patchStatus()} fallback={<span class="text-muted">{t("Patch inconnu")}</span>}>
        {(status) => (
          <span class="text-muted">
            {t("Patch")} <span class="text-base-content tabular-nums">{status().patch.split(".").slice(0, 2).join(".")}</span>
            <Show when={status().source === "offlineCacheFallback"}> <span class="text-warning">{t("hors ligne")}</span></Show>
          </span>
        )}
      </Show>
      <span class="text-muted">{t("Stats")} <span class="text-base-content">{formatEloLabel(props.store.config().eloBracket)}</span></span>
      <span class="text-muted">{t("Overlay")} <span class="text-base-content">{t(OVERLAY_STATES[props.store.overlayStatus().visibility])}</span></span>
    </div>
  );
}
