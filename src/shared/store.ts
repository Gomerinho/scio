import { createSignal, type Accessor } from "solid-js";

import {
  advanceMockTime,
  clearAiApiKey,
  DEFAULT_CONFIG,
  DEFAULT_SECRET_STATUS,
  DEFAULT_SNAPSHOT,
  fetchChampionNames,
  importRunes,
  persistConfig,
  rerollMockAugments,
  saveAiApiKey,
  selectMockScenario,
  setDataSourceMode,
  setOverlayInteractionMode,
  simulateMockBack,
  syncPatchData,
  toggleOverlayWindow,
} from "./ipc";
import {
  attachDerivedEffects,
  attachInitialSubscriptions,
  errorMessage,
  type StoreSignals,
} from "./store-effects";
import type {
  AiProvider,
  AppConfig,
  AppSnapshot,
  ChampSelectBundle,
  DataSourceMode,
  DataSyncStatus,
  MatchDecision,
  MockScenarioId,
  OverlayInteractionMode,
  RunePageRecommendation,
  SecretStatus,
} from "./types";

export interface ScioStore {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly overlayMode: Accessor<OverlayInteractionMode>;
  readonly decision: Accessor<MatchDecision | null>;
  readonly targetItemId: Accessor<number | null>;
  readonly champSelectBundle: Accessor<ChampSelectBundle | null>;
  readonly opponentOverride: Accessor<string | null>;
  readonly championNames: Accessor<readonly string[]>;
  readonly secretStatus: Accessor<SecretStatus>;
  readonly patchStatus: Accessor<DataSyncStatus | null>;
  readonly syncingPatch: Accessor<boolean>;
  readonly error: Accessor<string | null>;
  readonly loadScenario: (scenario: MockScenarioId) => Promise<void>;
  readonly setDataSource: (mode: DataSourceMode) => Promise<void>;
  readonly advanceTime: (deltaSec: number) => Promise<void>;
  readonly simulateBack: (gold: number) => Promise<void>;
  readonly selectTargetItem: (itemId: number | null) => void;
  readonly selectOpponentOverride: (opponentName: string | null) => void;
  readonly importRunes: (
    page: RunePageRecommendation | null,
    opponent: string | null,
  ) => Promise<void>;
  readonly rerollAugments: () => Promise<void>;
  readonly updateConfig: (next: AppConfig) => Promise<void>;
  readonly setOverlayMode: (mode: OverlayInteractionMode) => Promise<void>;
  readonly toggleOverlay: () => Promise<void>;
  readonly saveApiKey: (provider: AiProvider, key: string) => Promise<void>;
  readonly clearApiKey: (provider: AiProvider) => Promise<void>;
  readonly syncPatch: () => Promise<void>;
}

function buildStoreActions(s: StoreSignals): ScioStore {
  const runGuarded = async (action: () => Promise<void>): Promise<void> => {
    s.setError(null);
    try {
      await action();
    } catch (err: unknown) {
      s.setError(errorMessage(err));
    }
  };
  const runSnap = (action: () => Promise<AppSnapshot>): Promise<void> =>
    runGuarded(async () => {
      s.setSnapshot(await action());
    });

  return {
    snapshot: s.snapshot,
    config: s.config,
    overlayMode: s.overlayMode,
    decision: s.decision,
    targetItemId: s.targetItemId,
    champSelectBundle: s.champSelectBundle,
    opponentOverride: s.opponentOverride,
    championNames: s.championNames,
    secretStatus: s.secretStatus,
    patchStatus: s.patchStatus,
    syncingPatch: s.syncingPatch,
    error: s.error,
    loadScenario: (scenario) => {
      s.setTargetItemId(null);
      s.setOpponentOverride(null);
      return runSnap(() => selectMockScenario(scenario));
    },
    setDataSource: (mode) => runSnap(() => setDataSourceMode(mode)),
    advanceTime: (deltaSec) => runSnap(() => advanceMockTime(deltaSec)),
    simulateBack: (gold) => runSnap(() => simulateMockBack(gold)),
    selectTargetItem: (id) => {
      s.setTargetItemId(id);
    },
    selectOpponentOverride: (name) => {
      s.setOpponentOverride(name);
    },
    importRunes: (page, opponent) => runSnap(() => importRunes(page, opponent)),
    rerollAugments: () => runSnap(rerollMockAugments),
    updateConfig: (next) =>
      runGuarded(async () => {
        s.setConfig(await persistConfig(next));
      }),
    setOverlayMode: (mode) =>
      runGuarded(async () => {
        s.setOverlayMode(await setOverlayInteractionMode(mode));
      }),
    toggleOverlay: () =>
      runGuarded(async () => {
        await toggleOverlayWindow();
      }),
    saveApiKey: (provider, key) =>
      runGuarded(async () => {
        s.setSecretStatus(await saveAiApiKey(provider, key));
      }),
    clearApiKey: (provider) =>
      runGuarded(async () => {
        s.setSecretStatus(await clearAiApiKey(provider));
      }),
    syncPatch: () =>
      runGuarded(async () => {
        s.setSyncingPatch(true);
        try {
          s.setPatchStatus(await syncPatchData());
          s.setChampionNames(await fetchChampionNames());
        } finally {
          s.setSyncingPatch(false);
        }
      }),
  };
}

export function createScioStore(): ScioStore {
  const [snapshot, setSnapshot] = createSignal<AppSnapshot>(DEFAULT_SNAPSHOT);
  const [config, setConfig] = createSignal<AppConfig>(DEFAULT_CONFIG);
  const [overlayMode, setOverlayMode] = createSignal<OverlayInteractionMode>("locked");
  const [decision, setDecision] = createSignal<MatchDecision | null>(null);
  const [targetItemId, setTargetItemId] = createSignal<number | null>(null);
  const [champSelectBundle, setChampSelectBundle] = createSignal<ChampSelectBundle | null>(null);
  const [opponentOverride, setOpponentOverride] = createSignal<string | null>(null);
  const [championNames, setChampionNames] = createSignal<readonly string[]>([]);
  const [secretStatus, setSecretStatus] = createSignal<SecretStatus>(DEFAULT_SECRET_STATUS);
  const [patchStatus, setPatchStatus] = createSignal<DataSyncStatus | null>(null);
  const [syncingPatch, setSyncingPatch] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const signals: StoreSignals = {
    snapshot,
    setSnapshot,
    config,
    setConfig,
    overlayMode,
    setOverlayMode,
    decision,
    setDecision,
    targetItemId,
    setTargetItemId,
    champSelectBundle,
    setChampSelectBundle,
    opponentOverride,
    setOpponentOverride,
    championNames,
    setChampionNames,
    secretStatus,
    setSecretStatus,
    patchStatus,
    setPatchStatus,
    syncingPatch,
    setSyncingPatch,
    error,
    setError,
  };
  attachDerivedEffects(signals);
  attachInitialSubscriptions(signals);
  return buildStoreActions(signals);
}
