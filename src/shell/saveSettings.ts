import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import type { AppConfig } from "../shared/types";
import { pushToast } from "./toasts";

export async function saveSettings(store: ScioStore, next: AppConfig): Promise<void> {
  await store.updateConfig(next);
  if (store.error() === null) {
    pushToast("success", t("Réglage enregistré"));
  }
}
