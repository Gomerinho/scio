import { createEffect, createSignal, onMount, type Accessor } from "solid-js";

import {
  advanceMockTime, checkForUpdate, clearAiApiKey, DEFAULT_BUILD_CHOICE, DEFAULT_CONFIG,
  DEFAULT_OVERLAY_STATUS, DEFAULT_SECRET_STATUS, DEFAULT_SNAPSHOT, fetchAppVersion,
  fetchChampionNames, importItemSet, importRunes, importSummonerSpells, installUpdate,
  persistConfig, rerollMockAugments, saveAiApiKey, saveBuildChoice, selectMockScenario,
  setDataSourceMode, setOverlayInteractionMode, simulateMockBack, syncPatchData,
  toggleMockCombat, toggleOverlayWindow,
} from "./ipc";
import {
  attachDerivedEffects, attachInitialSubscriptions, errorMessage,
  type DerivedEffectHandles, type StoreSignals,
} from "./store-effects";
import type {
  AiProvider, AppConfig, AppPhase, AppSnapshot, BuildChoice, ChampSelectBundle, DataSourceMode,
  DataSyncStatus, DraftCoach, ImportItemSetRequest, ImportRunesRequest, MatchAdviceEnvelope,
  MatchDecision, MockScenarioId, OverlayInteractionMode, OverlayStatus, PoolRoleKey, SecretStatus,
  UpdateInfo, UpdateProgress,
} from "./types";

export interface Updater {
  readonly currentVersion: Accessor<string>;
  readonly available: Accessor<UpdateInfo | null>;
  readonly progress: Accessor<UpdateProgress | null>;
  readonly busy: Accessor<boolean>;
  readonly message: Accessor<string | null>;
  readonly allowed: Accessor<boolean>;
  readonly check: () => Promise<void>;
  readonly install: () => Promise<void>;
}

export function createUpdater(phase: Accessor<AppPhase>): Updater {
  const [currentVersion, setCurrentVersion] = createSignal("");
  const [available, setAvailable] = createSignal<UpdateInfo | null>(null);
  const [progress, setProgress] = createSignal<UpdateProgress | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [message, setMessage] = createSignal<string | null>(null);
  const allowed = (): boolean => phase() === "idle" || phase() === "client";

  const runCheck = async (automatic: boolean): Promise<boolean> => {
    setBusy(true);
    setMessage(null);
    try {
      const info = await checkForUpdate(automatic);
      setAvailable(info);
      if (!automatic && info === null) { setMessage("Scio est à jour."); }
      return true;
    } catch (err: unknown) {
      if (!automatic) { setMessage(errorMessage(err)); }
      return false;
    } finally {
      setBusy(false);
    }
  };

  let autoChecked = false;
  createEffect(() => {
    if (!autoChecked && allowed()) {
      autoChecked = true;
      void runCheck(true).then((ok) => { autoChecked = ok; });
    }
  });
  onMount(() => { void fetchAppVersion().then(setCurrentVersion); });

  const install = async (): Promise<void> => {
    setBusy(true);
    setMessage(null);
    setProgress({ downloaded: 0, total: null });
    try {
      await installUpdate((next) => { setProgress(next); });
    } catch (err: unknown) {
      setMessage(errorMessage(err));
      setProgress(null);
    } finally {
      setBusy(false);
    }
  };
  return { currentVersion, available, progress, busy, message, allowed, check: async () => { await runCheck(false); }, install };
}

export interface OverlayAiProps {
  readonly provider: AiProvider;
  readonly prefsKey: string;
  readonly envelope: MatchAdviceEnvelope | null;
  readonly loading: boolean;
  readonly onRequest: () => void;
}

export function overlayAiProps(store: ScioStore): OverlayAiProps {
  return {
    provider: store.config().ai.provider,
    prefsKey: store.aiPrefsKey(),
    envelope: store.aiMatchAdvice(),
    loading: store.aiLoading(),
    onRequest: () => { void store.requestAiMatchAdvice(); },
  };
}

export interface ScioStore {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly overlayMode: Accessor<OverlayInteractionMode>;
  readonly overlayStatus: Accessor<OverlayStatus>;
  readonly decision: Accessor<MatchDecision | null>;
  readonly aiMatchAdvice: Accessor<MatchAdviceEnvelope | null>;
  readonly aiPrefsKey: Accessor<string>;
  readonly aiLoading: Accessor<boolean>;
  readonly buildChoice: Accessor<BuildChoice>;
  readonly championId: Accessor<number>;
  readonly champSelectBundle: Accessor<ChampSelectBundle | null>;
  readonly opponentOverride: Accessor<string | null>;
  readonly roleOverride: Accessor<PoolRoleKey | null>;
  readonly draftCoach: Accessor<DraftCoach | null>;
  readonly importingItemSet: Accessor<boolean>;
  readonly championNames: Accessor<readonly string[]>;
  readonly secretStatus: Accessor<SecretStatus>;
  readonly patchStatus: Accessor<DataSyncStatus | null>;
  readonly syncingPatch: Accessor<boolean>;
  readonly error: Accessor<string | null>;
  readonly buildError: Accessor<string | null>;
  readonly loadScenario: (scenario: MockScenarioId) => Promise<void>;
  readonly setDataSource: (mode: DataSourceMode) => Promise<void>;
  readonly advanceTime: (deltaSec: number) => Promise<void>;
  readonly simulateBack: (gold: number) => Promise<void>;
  readonly toggleCombat: () => Promise<void>;
  readonly selectTargetItem: (itemId: number | null) => void;
  readonly requestAiMatchAdvice: () => Promise<void>;
  readonly selectOpponentOverride: (opponentName: string | null) => void;
  readonly selectRoleOverride: (role: PoolRoleKey | null) => void;
  readonly selectBuildPage: (championId: number, pageId: string) => void;
  readonly importRunes: (request: ImportRunesRequest) => Promise<void>;
  readonly importItemSet: (request: ImportItemSetRequest) => Promise<boolean>;
  readonly importSpells: (spells: readonly [number, number], expectedChampionId: number) => Promise<void>;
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

async function runImportItemSet(s: StoreSignals, request: ImportItemSetRequest): Promise<boolean> {
  s.setError(null);
  s.setImportingItemSet(true);
  try {
    s.setSnapshot(await importItemSet(request));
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
  try { await action(); } catch (err: unknown) { s.setError(errorMessage(err)); }
}

const runSnap = (s: StoreSignals, action: () => Promise<AppSnapshot>): Promise<void> =>
  runGuarded(s, async () => { s.setSnapshot(await action()); });

function currentChampionId(s: StoreSignals): number {
  const snap = s.snapshot();
  const picked = snap.phase === "champSelect" ? (snap.champSelect?.localChampionId ?? 0) : 0;
  return picked === 0 ? s.buildChoice().championId : picked;
}

const saveChoice = (s: StoreSignals, choice: BuildChoice): void => {
  void runGuarded(s, async () => { s.setBuildChoice(await saveBuildChoice(choice)); });
};

function buildStoreActions(s: StoreSignals, ai: DerivedEffectHandles): ScioStore {
  return {
    snapshot: s.snapshot, config: s.config, overlayMode: () => s.overlayStatus().mode,
    overlayStatus: s.overlayStatus, decision: s.decision, aiMatchAdvice: s.aiMatchAdvice,
    aiPrefsKey: ai.aiPrefsKey, aiLoading: s.aiLoading, buildChoice: s.buildChoice,
    championId: () => currentChampionId(s), champSelectBundle: s.champSelectBundle,
    opponentOverride: s.opponentOverride, roleOverride: s.roleOverride, draftCoach: s.draftCoach,
    importingItemSet: s.importingItemSet, championNames: s.championNames, secretStatus: s.secretStatus,
    patchStatus: s.patchStatus, syncingPatch: s.syncingPatch, error: s.error, buildError: s.buildError,
    loadScenario: (scenario) => { s.setOpponentOverride(null); s.setRoleOverride(null); ai.cancelAiMatchRequests(); return runSnap(s, () => selectMockScenario(scenario)); },
    setDataSource: (mode) => { ai.cancelAiMatchRequests(); return runSnap(s, () => setDataSourceMode(mode)); },
    advanceTime: (deltaSec) => runSnap(s, () => advanceMockTime(deltaSec)),
    simulateBack: (gold) => runSnap(s, () => simulateMockBack(gold)),
    toggleCombat: () => runSnap(s, toggleMockCombat),
    selectTargetItem: (id) => { const c = s.buildChoice(); saveChoice(s, { ...c, championId: currentChampionId(s), targetItemId: c.targetItemId === id ? null : id }); },
    requestAiMatchAdvice: ai.requestAiMatchAdvice,
    selectOpponentOverride: (name) => { s.setOpponentOverride(name); },
    selectRoleOverride: (role) => { s.setRoleOverride(role); },
    selectBuildPage: (championId, pageId) => { saveChoice(s, { championId, pageId, targetItemId: null, remembered: false }); },
    importRunes: (request) => runSnap(s, () => importRunes(request)),
    importItemSet: (request) => runImportItemSet(s, request),
    importSpells: (spells, id) => runSnap(s, () => importSummonerSpells(spells, id)),
    rerollAugments: () => runSnap(s, rerollMockAugments),
    updateConfig: (next) => runGuarded(s, async () => { s.setConfig(await persistConfig(next)); }),
    setOverlayMode: (mode) => runGuarded(s, async () => { s.setOverlayStatus(await setOverlayInteractionMode(mode)); }),
    toggleOverlay: () => runGuarded(s, async () => { s.setOverlayStatus(await toggleOverlayWindow()); }),
    saveApiKey: (provider, key) => runGuarded(s, async () => { s.setSecretStatus(await saveAiApiKey(provider, key)); }),
    clearApiKey: (provider) => runGuarded(s, async () => { s.setSecretStatus(await clearAiApiKey(provider)); }),
    syncPatch: () => runGuarded(s, () => runSyncPatch(s)),
  };
}

export function createScioStore(overlayOnly = false): ScioStore {
  const [snapshot, setSnapshot] = createSignal<AppSnapshot>(DEFAULT_SNAPSHOT);
  const [config, setConfig] = createSignal<AppConfig>(DEFAULT_CONFIG);
  const [overlayStatus, setOverlayStatus] = createSignal<OverlayStatus>(DEFAULT_OVERLAY_STATUS);
  const [decision, setDecision] = createSignal<MatchDecision | null>(null);
  const [aiMatchAdvice, setAiMatchAdvice] = createSignal<MatchAdviceEnvelope | null>(null);
  const [aiLoading, setAiLoading] = createSignal(false);
  const [buildChoice, setBuildChoice] = createSignal<BuildChoice>(DEFAULT_BUILD_CHOICE);
  const [champSelectBundle, setChampSelectBundle] = createSignal<ChampSelectBundle | null>(null);
  const [opponentOverride, setOpponentOverride] = createSignal<string | null>(null);
  const [roleOverride, setRoleOverride] = createSignal<PoolRoleKey | null>(null);
  const [draftCoach, setDraftCoach] = createSignal<DraftCoach | null>(null);
  const [importingItemSet, setImportingItemSet] = createSignal(false);
  const [championNames, setChampionNames] = createSignal<readonly string[]>([]);
  const [secretStatus, setSecretStatus] = createSignal<SecretStatus>(DEFAULT_SECRET_STATUS);
  const [patchStatus, setPatchStatus] = createSignal<DataSyncStatus | null>(null);
  const [syncingPatch, setSyncingPatch] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [buildError, setBuildError] = createSignal<string | null>(null);
  const signals: StoreSignals = {
    snapshot, setSnapshot, config, setConfig, overlayStatus, setOverlayStatus, decision, setDecision,
    aiMatchAdvice, setAiMatchAdvice, aiLoading, setAiLoading, buildChoice, setBuildChoice,
    champSelectBundle, setChampSelectBundle, opponentOverride, setOpponentOverride,
    roleOverride, setRoleOverride, draftCoach, setDraftCoach, importingItemSet, setImportingItemSet,
    championNames, setChampionNames, secretStatus, setSecretStatus, patchStatus, setPatchStatus,
    syncingPatch, setSyncingPatch, error, setError, buildError, setBuildError,
  };
  const aiHandles = attachDerivedEffects(signals, overlayOnly);
  attachInitialSubscriptions(signals, overlayOnly);
  return buildStoreActions(signals, aiHandles);
}
