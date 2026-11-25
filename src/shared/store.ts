import { createSignal, onCleanup, onMount, type Accessor } from "solid-js";

import {
  advanceMockTime,
  DEFAULT_CONFIG,
  DEFAULT_SNAPSHOT,
  fetchConfig,
  fetchSnapshot,
  importMockRunes,
  persistConfig,
  rerollMockAugments,
  selectMockScenario,
  simulateMockBack,
  subscribeState,
  toggleOverlayWindow,
} from "./ipc";
import type { AppConfig, AppSnapshot, MockScenarioId } from "./types";

export interface ScioStore {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly error: Accessor<string | null>;
  readonly loadScenario: (scenario: MockScenarioId) => Promise<void>;
  readonly advanceTime: (deltaSec: number) => Promise<void>;
  readonly simulateBack: (gold: number) => Promise<void>;
  readonly importRunes: () => Promise<void>;
  readonly rerollAugments: () => Promise<void>;
  readonly updateConfig: (next: AppConfig) => Promise<void>;
  readonly toggleOverlay: () => Promise<void>;
}

function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export function createScioStore(): ScioStore {
  const [snapshot, setSnapshot] = createSignal<AppSnapshot>(DEFAULT_SNAPSHOT);
  const [config, setConfig] = createSignal<AppConfig>(DEFAULT_CONFIG);
  const [error, setError] = createSignal<string | null>(null);

  const runSnapshotAction = async (action: () => Promise<AppSnapshot>): Promise<void> => {
    setError(null);
    try {
      const next = await action();
      setSnapshot(next);
    } catch (err: unknown) {
      setError(errorMessage(err));
    }
  };

  onMount(() => {
    let unlisten: (() => void) | undefined;
    void (async () => {
      try {
        const [initialSnapshot, initialConfig] = await Promise.all([
          fetchSnapshot(),
          fetchConfig(),
        ]);
        setSnapshot(initialSnapshot);
        setConfig(initialConfig);
        unlisten = await subscribeState((next) => {
          setSnapshot(next);
        });
      } catch (err: unknown) {
        setError(errorMessage(err));
      }
    })();

    onCleanup(() => {
      unlisten?.();
    });
  });

  return {
    snapshot,
    config,
    error,
    loadScenario: (scenario) => runSnapshotAction(() => selectMockScenario(scenario)),
    advanceTime: (deltaSec) => runSnapshotAction(() => advanceMockTime(deltaSec)),
    simulateBack: (gold) => runSnapshotAction(() => simulateMockBack(gold)),
    importRunes: () => runSnapshotAction(importMockRunes),
    rerollAugments: () => runSnapshotAction(rerollMockAugments),
    updateConfig: async (next) => {
      setError(null);
      try {
        const saved = await persistConfig(next);
        setConfig(saved);
      } catch (err: unknown) {
        setError(errorMessage(err));
      }
    },
    toggleOverlay: async () => {
      setError(null);
      try {
        await toggleOverlayWindow();
      } catch (err: unknown) {
        setError(errorMessage(err));
      }
    },
  };
}
