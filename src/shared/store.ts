import { createSignal, type Accessor } from "solid-js";

import {
  advanceMockTime,
  clearAiApiKey,
  DEFAULT_CONFIG,
  DEFAULT_OVERLAY_STATUS,
  DEFAULT_SECRET_STATUS,
  DEFAULT_SNAPSHOT,
  fetchChampionNames,
  importItemSet,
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
  type DerivedEffectHandles,
  type StoreSignals,
} from "./store-effects";
import type {
  AiProvider,
  AppConfig,
  AppSnapshot,
  ChampSelectBundle,
  DataSourceMode,
  DataSyncStatus,
  ImportItemSetRequest,
  ImportRunesRequest,
  MatchAdviceEnvelope,
  MatchDecision,
  MockScenarioId,
  OverlayInteractionMode,
  OverlayStatus,
  PoolRoleKey,
  SecretStatus,
} from "./types";

export { createUpdater, type Updater } from "./updater";

export interface ScioStore {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly overlayMode: Accessor<OverlayInteractionMode>;
  readonly overlayStatus: Accessor<OverlayStatus>;
  readonly decision: Accessor<MatchDecision | null>;
  readonly aiMatchAdvice: Accessor<MatchAdviceEnvelope | null>;
  readonly aiPrefsKey: Accessor<string>;
  readonly aiLoading: Accessor<boolean>;
  readonly targetItemId: Accessor<number | null>;
  readonly champSelectBundle: Accessor<ChampSelectBundle | null>;
  readonly opponentOverride: Accessor<string | null>;
  readonly roleOverride: Accessor<PoolRoleKey | null>;
  readonly selectedBuildVariantIdx: Accessor<number>;
  readonly importedItemSetKey: Accessor<string | null>;
  readonly importingItemSet: Accessor<boolean>;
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
  readonly requestAiMatchAdvice: () => Promise<void>;
  readonly selectOpponentOverride: (opponentName: string | null) => void;
  readonly selectRoleOverride: (role: PoolRoleKey | null) => void;
  readonly selectBuildVariantIdx: (idx: number) => void;
  readonly importRunes: (request: ImportRunesRequest) => Promise<void>;
  readonly importItemSet: (request: ImportItemSetRequest, variantKey: string) => Promise<boolean>;
  readonly rerollAugments: () => Promise<void>;
  readonly updateConfig: (next: AppConfig) => Promise<void>;
  readonly setOverlayMode: (mode: OverlayInteractionMode) => Promise<void>;
  readonly toggleOverlay: () => Promise<void>;
  readonly saveApiKey: (provider: AiProvider, key: string) => Promise<void>;
  readonly clearApiKey: (provider: AiProvider) => Promise<void>;
  readonly syncPatch: () => Promise<void>;
}

async function runSyncPatch(s: StoreSignals): Promise<void> {
  s.setSyncingPatch(true);
  try {
    s.setPatchStatus(await syncPatchData());
    s.setChampionNames(await fetchChampionNames());
  } finally {
    s.setSyncingPatch(false);
  }
}

async function runImportItemSet(
  s: StoreSignals,
  request: ImportItemSetRequest,
  variantKey: string,
): Promise<boolean> {
  s.setError(null);
  s.setImportingItemSet(true);
  try {
    s.setSnapshot(await importItemSet(request));
    s.setImportedItemSetKey(variantKey);
    return true;
  } catch (err: unknown) {
    s.setError(errorMessage(err));
    return false;
  } finally {
    s.setImportingItemSet(false);
  }
}

async function runGuarded(s: StoreSignals, action: () => Promise<void>): Promise<void> {
  s.setError(null);
  try {
    await action();
  } catch (err: unknown) {
    s.setError(errorMessage(err));
  }
}

function runSnap(s: StoreSignals, action: () => Promise<AppSnapshot>): Promise<void> {
  return runGuarded(s, async () => {
    s.setSnapshot(await action());
  });
}

function buildStoreActions(s: StoreSignals, ai: DerivedEffectHandles): ScioStore {
  return {
    snapshot: s.snapshot,
    config: s.config,
    overlayMode: () => s.overlayStatus().mode,
    overlayStatus: s.overlayStatus,
    decision: s.decision,
    aiMatchAdvice: s.aiMatchAdvice,
    aiPrefsKey: ai.aiPrefsKey,
    aiLoading: s.aiLoading,
    targetItemId: s.targetItemId,
    champSelectBundle: s.champSelectBundle,
    opponentOverride: s.opponentOverride,
    roleOverride: s.roleOverride,
    selectedBuildVariantIdx: s.selectedBuildVariantIdx,
    importedItemSetKey: s.importedItemSetKey,
    importingItemSet: s.importingItemSet,
    championNames: s.championNames,
    secretStatus: s.secretStatus,
    patchStatus: s.patchStatus,
    syncingPatch: s.syncingPatch,
    error: s.error,
    loadScenario: (scenario) => {
      s.setTargetItemId(null);
      s.setOpponentOverride(null);
      s.setRoleOverride(null);
      s.setSelectedBuildVariantIdx(0);
      s.setImportedItemSetKey(null);
      ai.cancelAiMatchRequests();
      return runSnap(s, () => selectMockScenario(scenario));
    },
    setDataSource: (mode) => {
      ai.cancelAiMatchRequests();
      return runSnap(s, () => setDataSourceMode(mode));
    },
    advanceTime: (deltaSec) => runSnap(s, () => advanceMockTime(deltaSec)),
    simulateBack: (gold) => runSnap(s, () => simulateMockBack(gold)),
    selectTargetItem: (id) => { s.setTargetItemId(id); },
    requestAiMatchAdvice: ai.requestAiMatchAdvice,
    selectOpponentOverride: (name) => { s.setOpponentOverride(name); },
    selectRoleOverride: (role) => { s.setRoleOverride(role); },
    selectBuildVariantIdx: (idx) => { s.setSelectedBuildVariantIdx(idx); },
    importRunes: (request) => runSnap(s, () => importRunes(request)),
    importItemSet: (request, variantKey) => runImportItemSet(s, request, variantKey),
    rerollAugments: () => runSnap(s, rerollMockAugments),
    updateConfig: (next) => runGuarded(s, async () => { s.setConfig(await persistConfig(next)); }),
    setOverlayMode: (mode) => runGuarded(s, async () => { s.setOverlayStatus(await setOverlayInteractionMode(mode)); }),
    toggleOverlay: () => runGuarded(s, async () => { s.setOverlayStatus(await toggleOverlayWindow()); }),
    saveApiKey: (provider, key) => runGuarded(s, async () => { s.setSecretStatus(await saveAiApiKey(provider, key)); }),
    clearApiKey: (provider) => runGuarded(s, async () => { s.setSecretStatus(await clearAiApiKey(provider)); }),
    syncPatch: () => runGuarded(s, () => runSyncPatch(s)),
  };
}

export function createScioStore(): ScioStore {
  const [snapshot, setSnapshot] = createSignal<AppSnapshot>(DEFAULT_SNAPSHOT);
  const [config, setConfig] = createSignal<AppConfig>(DEFAULT_CONFIG);
  const [overlayStatus, setOverlayStatus] = createSignal<OverlayStatus>(DEFAULT_OVERLAY_STATUS);
  const [decision, setDecision] = createSignal<MatchDecision | null>(null);
  const [aiMatchAdvice, setAiMatchAdvice] = createSignal<MatchAdviceEnvelope | null>(null);
  const [aiLoading, setAiLoading] = createSignal(false);
  const [targetItemId, setTargetItemId] = createSignal<number | null>(null);
  const [champSelectBundle, setChampSelectBundle] = createSignal<ChampSelectBundle | null>(null);
  const [opponentOverride, setOpponentOverride] = createSignal<string | null>(null);
  const [roleOverride, setRoleOverride] = createSignal<PoolRoleKey | null>(null);
  const [selectedBuildVariantIdx, setSelectedBuildVariantIdx] = createSignal(0);
  const [importedItemSetKey, setImportedItemSetKey] = createSignal<string | null>(null);
  const [importingItemSet, setImportingItemSet] = createSignal(false);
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
    overlayStatus,
    setOverlayStatus,
    decision,
    setDecision,
    aiMatchAdvice,
    setAiMatchAdvice,
    aiLoading,
    setAiLoading,
    targetItemId,
    setTargetItemId,
    champSelectBundle,
    setChampSelectBundle,
    opponentOverride,
    setOpponentOverride,
    roleOverride,
    setRoleOverride,
    selectedBuildVariantIdx,
    setSelectedBuildVariantIdx,
    importedItemSetKey,
    setImportedItemSetKey,
    importingItemSet,
    setImportingItemSet,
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
  const aiHandles = attachDerivedEffects(signals);
  attachInitialSubscriptions(signals);
  return buildStoreActions(signals, aiHandles);
}
