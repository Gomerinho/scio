import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime } from "./ipc";

export type ProviderStatus = "ok" | "network" | "broken";

export interface ProviderHealth {
  readonly provider: string;
  readonly status: ProviderStatus;
  readonly detail: string;
  readonly checkedAt: number;
}

export function fetchMetaHealth(): Promise<readonly ProviderHealth[]> {
  return isTauriRuntime() ? invoke<readonly ProviderHealth[]>("get_meta_health") : Promise.resolve([]);
}
