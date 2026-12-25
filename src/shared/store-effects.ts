import { createEffect, createMemo, onCleanup, onMount, type Accessor, type Setter } from "solid-js";

import { setIconManifest } from "./icons";
import {
  fetchAiMatchAdvice, fetchBuildChoice, fetchChampionNames, fetchChampSelectBundle, fetchConfig, fetchDraftCoach,
  fetchIconManifest, fetchMatchDecision, fetchOverlayStatus, fetchPatchStatus, fetchSecretStatus,
  fetchSnapshot, subscribeBuildChoice, subscribeConfig, subscribeOverlayStatus, subscribeState,
} from "./ipc";
import type {
  AppConfig, AppSnapshot, BuildChoice, ChampSelectBundle, DataSyncStatus, DraftCoach,
  MatchAdviceEnvelope, MatchDecision, OverlayStatus, PoolRoleKey, SecretStatus,
} from "./types";

export interface StoreSignals {
  readonly snapshot: Accessor<AppSnapshot>; readonly setSnapshot: Setter<AppSnapshot>;
  readonly config: Accessor<AppConfig>; readonly setConfig: Setter<AppConfig>;
  readonly overlayStatus: Accessor<OverlayStatus>; readonly setOverlayStatus: Setter<OverlayStatus>;
  readonly decision: Accessor<MatchDecision | null>; readonly setDecision: Setter<MatchDecision | null>;
  readonly aiMatchAdvice: Accessor<MatchAdviceEnvelope | null>; readonly setAiMatchAdvice: Setter<MatchAdviceEnvelope | null>;
  readonly aiLoading: Accessor<boolean>; readonly setAiLoading: Setter<boolean>;
  readonly buildChoice: Accessor<BuildChoice>; readonly setBuildChoice: Setter<BuildChoice>;
  readonly champSelectBundle: Accessor<ChampSelectBundle | null>; readonly setChampSelectBundle: Setter<ChampSelectBundle | null>;
  readonly opponentOverride: Accessor<string | null>; readonly setOpponentOverride: Setter<string | null>;
  readonly roleOverride: Accessor<PoolRoleKey | null>; readonly setRoleOverride: Setter<PoolRoleKey | null>;
  readonly draftCoach: Accessor<DraftCoach | null>; readonly setDraftCoach: Setter<DraftCoach | null>;
  readonly importingItemSet: Accessor<boolean>; readonly setImportingItemSet: Setter<boolean>;
  readonly championNames: Accessor<readonly string[]>; readonly setChampionNames: Setter<readonly string[]>;
  readonly secretStatus: Accessor<SecretStatus>; readonly setSecretStatus: Setter<SecretStatus>;
  readonly patchStatus: Accessor<DataSyncStatus | null>; readonly setPatchStatus: Setter<DataSyncStatus | null>;
  readonly syncingPatch: Accessor<boolean>; readonly setSyncingPatch: Setter<boolean>;
  readonly error: Accessor<string | null>; readonly setError: Setter<string | null>;
  readonly buildError: Accessor<string | null>; readonly setBuildError: Setter<string | null>;
}

export interface DerivedEffectHandles {
  readonly aiPrefsKey: Accessor<string>;
  readonly requestAiMatchAdvice: () => Promise<void>;
  readonly cancelAiMatchRequests: () => void;
}

export function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

function isNode(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function share<T>(prev: T, next: T): T {
  if (!isNode(prev) || !isNode(next) || Array.isArray(prev) !== Array.isArray(next)) { return next; }
  const target: Record<string, unknown> = next;
  const keys = Object.keys(target);
  let same = keys.length === Object.keys(prev).length;
  for (const key of keys) {
    const kept = share(prev[key], target[key]);
    same &&= kept === prev[key] && key in prev;
    target[key] = kept;
  }
  return same ? prev : next;
}

const choiceKey = (choice: BuildChoice): string => `${choice.pageId ?? ""}|${String(choice.targetItemId ?? "")}`;

function buildAiTriggerKey(s: StoreSignals, aiPrefsKey: string): string | null {
  const snap = s.snapshot();
  if (snap.phase !== "inGame" || snap.inGame === null || s.config().ai.provider === "off") { return null; }
  const ig = snap.inGame;
  const buying = ig.atFountain || ig.isDead;
  const localItems = ig.players.find((p) => p.isLocalPlayer)?.items.map((it) => it.id).join(",") ?? "";
  const clockBucket = buying ? Math.floor(ig.gameTimeSec / 15) : Math.floor(ig.gameTimeSec / 120);
  return `${ig.activeChampion}|${buying ? "1" : "0"}|${String(Math.floor(ig.currentGold / 200))}|${String(ig.freeItemSlots)}|${localItems}|${choiceKey(s.buildChoice())}|${String(clockBucket)}|${aiPrefsKey}`;
}

function attachAiMatchEffect(s: StoreSignals): DerivedEffectHandles {
  let aiSeq = 0;
  const aiPrefsKey = createMemo(() => {
    const ai = s.config().ai;
    const sec = s.secretStatus();
    return `${ai.provider}:${ai.model}:${ai.baseUrl}:${String(ai.maxCallsPerGame)}:${String(sec.geminiConfigured)}:${String(sec.openAiConfigured)}:${String(sec.jevConfigured)}`;
  });
  const triggerKey = createMemo(() => buildAiTriggerKey(s, aiPrefsKey()));
  const cancelAi = (): void => { aiSeq += 1; s.setAiMatchAdvice(null); s.setAiLoading(false); };

  const runFetch = async (force: boolean): Promise<void> => {
    const key = aiPrefsKey();
    const seq = ++aiSeq;
    if (force) { s.setAiLoading(true); }
    try {
      const res = await fetchAiMatchAdvice(force);
      if (seq === aiSeq && key === aiPrefsKey() && s.snapshot().phase === "inGame") { s.setAiMatchAdvice(res); }
    } catch {
      if (seq === aiSeq) { s.setAiMatchAdvice(null); }
    } finally {
      if (force && seq === aiSeq) { s.setAiLoading(false); }
    }
  };

  createEffect(() => {
    if (triggerKey() === null) { cancelAi(); return; }
    void runFetch(false);
  });
  return { aiPrefsKey, requestAiMatchAdvice: () => runFetch(true), cancelAiMatchRequests: cancelAi };
}

function failBuild(s: StoreSignals, buildShown: boolean, err: unknown): void {
  (buildShown ? s.setError : s.setBuildError)(errorMessage(err));
}

function resetChampSelectState(s: StoreSignals, clearOverrides: boolean): void {
  s.setChampSelectBundle(null);
  s.setBuildError(null);
  if (clearOverrides) { s.setOpponentOverride(null); s.setRoleOverride(null); }
}

function attachChampSelectEffect(s: StoreSignals): void {
  let csSeq = 0;
  let lastChampSelectChamp = 0;
  const prefsKey = createMemo(() => `${s.config().eloBracket}:${s.config().flashKey}:${JSON.stringify(s.config().championPool)}`);
  const champId = createMemo((): number => {
    const snap = s.snapshot();
    return snap.phase === "champSelect" && snap.champSelect !== null ? snap.champSelect.localChampionId : 0;
  });
  const lobbyKey = createMemo((): string | null => {
    const snap = s.snapshot();
    if (snap.phase !== "champSelect" || snap.champSelect === null) { return null; }
    const cs = snap.champSelect;
    const enemies = cs.enemies.map((p) => p.champion).join(",");
    return `${snap.gameMode ?? ""}|${String(cs.localChampionId)}|${cs.assignedRole}|${String(cs.detectedOpponentId ?? "")}|${cs.detectedOpponent}|${enemies}|${cs.spells.join(",")}|${String(cs.importedRunes?.championId ?? "")}`;
  });

  createEffect(() => {
    const key = lobbyKey();
    const prefs = prefsKey();
    const opp = s.opponentOverride();
    const role = s.roleOverride();
    if (key === null) {
      csSeq += 1;
      lastChampSelectChamp = 0;
      resetChampSelectState(s, true);
      return;
    }
    const currentChamp = champId();
    if (currentChamp !== lastChampSelectChamp) {
      lastChampSelectChamp = currentChamp;
      csSeq += 1;
      resetChampSelectState(s, opp !== null || role !== null);
      if (opp !== null || role !== null) { return; }
    }
    const seq = ++csSeq;
    void fetchChampSelectBundle(opp, role)
      .then((bundle) => { if (seq === csSeq && prefs === prefsKey() && lobbyKey() === key) { s.setChampSelectBundle(bundle); } })
      .catch((err: unknown) => { if (seq === csSeq) { failBuild(s, s.champSelectBundle() !== null, err); } });
  });
}

function attachDraftEffect(s: StoreSignals): void {
  let seq = 0;
  const key = createMemo((): string | null => {
    const snap = s.snapshot();
    const cs = snap.champSelect;
    if (snap.phase !== "champSelect" || cs === null) { return null; }
    const names = (picks: typeof cs.allies): string => picks.map((p) => p.champion).join(",");
    return [
      snap.gameMode ?? "", String(cs.localChampionId), cs.assignedRole, String(cs.detectedOpponentId ?? ""),
      s.opponentOverride() ?? "", s.roleOverride() ?? "", names(cs.allies), names(cs.enemies),
      cs.bans.join(","), cs.bench.join(","), JSON.stringify(s.config().championPool), s.config().eloBracket,
    ].join("|");
  });

  createEffect(() => {
    const current = key();
    const opp = s.opponentOverride();
    const role = s.roleOverride();
    const mine = ++seq;
    if (current === null) { s.setDraftCoach(null); return; }
    void fetchDraftCoach(opp, role)
      .then((coach) => { if (mine === seq) { s.setDraftCoach(coach); } })
      .catch(() => { if (mine === seq) { s.setDraftCoach(null); } });
  });
}

export function attachDerivedEffects(s: StoreSignals, overlayOnly: boolean): DerivedEffectHandles {
  let decisionSeq = 0;
  let iconSeq = 0;
  const eloBracket = createMemo(() => s.config().eloBracket);
  const iconRefreshKey = createMemo(() => `${s.snapshot().phase}:${s.patchStatus()?.patch ?? ""}`);

  createEffect(() => {
    iconRefreshKey();
    const seq = ++iconSeq;
    void fetchIconManifest().then((next) => { if (seq === iconSeq && next !== null) { setIconManifest(next); } }).catch(() => {});
  });

  createEffect(() => {
    const snap = s.snapshot();
    const choice = s.buildChoice();
    const elo = eloBracket();
    if (snap.phase !== "inGame" || snap.inGame === null) {
      decisionSeq += 1;
      s.setDecision(null);
      return;
    }
    const seq = ++decisionSeq;
    void fetchMatchDecision()
      .then((res) => { if (seq === decisionSeq && elo === eloBracket() && choice === s.buildChoice()) { s.setDecision((prev) => share(prev, res)); } })
      .catch((err: unknown) => { if (seq === decisionSeq) { failBuild(s, s.decision() !== null, err); } });
  });

  if (!overlayOnly) {
    attachChampSelectEffect(s);
    attachDraftEffect(s);
  }
  return attachAiMatchEffect(s);
}

export function attachInitialSubscriptions(s: StoreSignals, overlayOnly: boolean): void {
  const onError = (err: unknown): void => { s.setError(errorMessage(err)); };

  onMount(() => {
    let active = true;
    const unlisteners: (() => void)[] = [];
    const hydrate = <T>(promise: Promise<T>, apply: (value: T) => void): void => {
      void promise.then((value) => { if (active) { apply(value); } }).catch(onError);
    };
    const syncChannel = <T>(subscribe: (cb: (next: T) => void) => Promise<() => void>, initial: Promise<T>, apply: (value: T) => void): void => {
      let receivedLive = false;
      void subscribe((next) => { if (active) { receivedLive = true; apply(next); } })
        .then((unlisten) => { if (active) { unlisteners.push(unlisten); } else { unlisten(); } })
        .catch(onError);
      hydrate(initial, (value) => { if (!receivedLive) { apply(value); } });
    };

    syncChannel(subscribeState, fetchSnapshot(), (snap) => { s.setSnapshot((prev) => share(prev, snap)); });
    syncChannel(subscribeBuildChoice, fetchBuildChoice(), (choice) => { s.setBuildChoice(choice); });
    syncChannel(subscribeConfig, fetchConfig(), (cfg) => { s.setConfig(cfg); });
    syncChannel(subscribeOverlayStatus, fetchOverlayStatus(), (status) => { s.setOverlayStatus(status); });
    if (!overlayOnly) {
      hydrate(fetchChampionNames(), (names) => { s.setChampionNames(names); });
    }
    hydrate(fetchSecretStatus(), (secrets) => { s.setSecretStatus(secrets); });
    hydrate(fetchPatchStatus(), (patch) => { s.setPatchStatus(patch); });

    onCleanup(() => {
      active = false;
      for (const unlisten of unlisteners) { unlisten(); }
    });
  });
}
