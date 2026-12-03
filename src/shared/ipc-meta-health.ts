import { invoke } from "@tauri-apps/api/core";

import { isTauriRuntime } from "./ipc";

export type ProviderStatus = "ok" | "network" | "broken";
export type ResolutionSource = "snapshot" | "scraping" | "fallback";

export interface ProviderHealth {
  readonly provider: string;
  readonly status: ProviderStatus;
  readonly detail: string;
  readonly checkedAt: number;
}

export interface MetaHealthReport {
  readonly activeSource: ResolutionSource | null;
  readonly snapshotAgeSecs: number | null;
  readonly snapshotPatch: string | null;
  readonly providers: readonly ProviderHealth[];
}

const EMPTY_REPORT: MetaHealthReport = {
  activeSource: null,
  snapshotAgeSecs: null,
  snapshotPatch: null,
  providers: [],
};

export function fetchMetaHealth(): Promise<MetaHealthReport> {
  return isTauriRuntime() ? invoke<MetaHealthReport>("get_meta_health") : Promise.resolve(EMPTY_REPORT);
}
