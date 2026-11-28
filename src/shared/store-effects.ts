import { createEffect, createMemo, onCleanup, onMount, type Accessor, type Setter } from "solid-js";

import {
  fetchChampionNames,
  fetchChampSelectBundle,
  fetchConfig,
  fetchIconManifest,
  fetchMatchDecision,
  fetchOverlayStatus,
  fetchPatchStatus,
  fetchSecretStatus,
  fetchSnapshot,
  subscribeConfig,
  subscribeOverlayStatus,
  subscribeState,
} from "./ipc";
import { setIconManifest } from "./icons";
import { fetchAiMatchAdvice } from "./ipc-ai";
import type {
  AppConfig,
  AppSnapshot,
  ChampSelectBundle,
  DataSyncStatus,
  MatchAdviceEnvelope,
  MatchDecision,
  OverlayStatus,
  SecretStatus,
} from "./types";

export interface StoreSignals {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly setSnapshot: Setter<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly setConfig: Setter<AppConfig>;
  readonly overlayStatus: Accessor<OverlayStatus>;
  readonly setOverlayStatus: Setter<OverlayStatus>;
  readonly decision: Accessor<MatchDecision | null>;
  readonly setDecision: Setter<MatchDecision | null>;
  readonly aiMatchAdvice: Accessor<MatchAdviceEnvelope | null>;
  readonly setAiMatchAdvice: Setter<MatchAdviceEnvelope | null>;
  readonly aiLoading: Accessor<boolean>;
  readonly setAiLoading: Setter<boolean>;
  readonly targetItemId: Accessor<number | null>;
  readonly setTargetItemId: Setter<number | null>;
  readonly champSelectBundle: Accessor<ChampSelectBundle | null>;
  readonly setChampSelectBundle: Setter<ChampSelectBundle | null>;
  readonly opponentOverride: Accessor<string | null>;
  readonly setOpponentOverride: Setter<string | null>;
  readonly championNames: Accessor<readonly string[]>;
  readonly setChampionNames: Setter<readonly string[]>;
  readonly secretStatus: Accessor<SecretStatus>;
  readonly setSecretStatus: Setter<SecretStatus>;
  readonly patchStatus: Accessor<DataSyncStatus | null>;
  readonly setPatchStatus: Setter<DataSyncStatus | null>;
  readonly syncingPatch: Accessor<boolean>;
  readonly setSyncingPatch: Setter<boolean>;
  readonly error: Accessor<string | null>;
  readonly setError: Setter<string | null>;
}

export interface DerivedEffectHandles {
  readonly aiPrefsKey: Accessor<string>;
  readonly requestAiMatchAdvice: () => Promise<void>;
  readonly cancelAiMatchRequests: () => void;
}

export function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

function buildAiTriggerKey(s: StoreSignals, aiPrefsKey: string): string | null {
  const snap = s.snapshot();
  if (snap.phase !== "inGame" || snap.inGame === null || s.config().ai.provider === "off") {
    return null;
  }
  const ig = snap.inGame;
  const buying = ig.atFountain || ig.isDead;
  const localItems = ig.players
    .find((p) => p.isLocalPlayer)
    ?.items.map((it) => it.id)
    .join(",");
  const clockBucket = buying ? Math.floor(ig.gameTimeSec / 15) : Math.floor(ig.gameTimeSec / 120);
  return [
    ig.activeChampion,
    buying ? "1" : "0",
    String(Math.floor(ig.currentGold / 200)),
    String(ig.freeItemSlots),
    localItems ?? "",
    String(s.targetItemId() ?? ""),
    String(clockBucket),
    aiPrefsKey,
  ].join("|");
}

function attachAiMatchEffect(s: StoreSignals): DerivedEffectHandles {
  let aiSeq = 0;
  const aiPrefsKey = createMemo(() => {
    const ai = s.config().ai;
    const sec = s.secretStatus();
    return `${ai.provider}:${ai.model}:${ai.baseUrl}:${String(ai.maxCallsPerGame)}:${String(sec.geminiConfigured)}:${String(sec.openAiConfigured)}:${String(sec.jevConfigured)}`;
  });
  const triggerKey = createMemo(() => buildAiTriggerKey(s, aiPrefsKey()));

  const runFetch = async (force: boolean): Promise<void> => {
    const key = aiPrefsKey();
    const target = s.targetItemId();
    const seq = ++aiSeq;
    if (force) {
      s.setAiLoading(true);
    }
    try {
      const res = await fetchAiMatchAdvice(target, force);
      if (seq === aiSeq && key === aiPrefsKey() && s.snapshot().phase === "inGame") {
        s.setAiMatchAdvice(res);
      }
    } catch {
    } finally {
      if (force && seq === aiSeq) {
        s.setAiLoading(false);
      }
    }
  };

  createEffect(() => {
    if (triggerKey() === null) {
      aiSeq += 1;
      s.setAiMatchAdvice(null);
      s.setAiLoading(false);
      return;
    }
    void runFetch(false);
  });

  return {
    aiPrefsKey,
    requestAiMatchAdvice: () => runFetch(true),
    cancelAiMatchRequests: () => {
      aiSeq += 1;
      s.setAiMatchAdvice(null);
      s.setAiLoading(false);
    },
  };
}

export function attachDerivedEffects(s: StoreSignals): DerivedEffectHandles {
  let decisionSeq = 0;
  let csSeq = 0;
  let lastChampSelectChamp = 0;
  const eloBracket = createMemo(() => s.config().eloBracket);
  const champSelectPrefsKey = createMemo(
    () => `${s.config().eloBracket}:${JSON.stringify(s.config().championPool)}`,
  );
  const iconRefreshKey = createMemo(() => `${s.snapshot().phase}:${s.patchStatus()?.patch ?? ""}`);

  let iconSeq = 0;
  createEffect(() => {
    iconRefreshKey();
    const seq = ++iconSeq;
    void fetchIconManifest()
      .then((next) => {
        if (seq === iconSeq && next !== null) {
          setIconManifest(next);
        }
      })
      .catch(() => {});
  });

  createEffect(() => {
    const snap = s.snapshot();
    const target = s.targetItemId();
    const elo = eloBracket();
    if (snap.phase !== "inGame" || snap.inGame === null) {
      s.setDecision(null);
      return;
    }
    const seq = ++decisionSeq;
    void fetchMatchDecision(target)
      .then((res) => {
        if (seq === decisionSeq && elo === eloBracket()) {
          s.setDecision(res);
        }
      })
      .catch((err: unknown) => {
        if (seq === decisionSeq) {
          s.setError(errorMessage(err));
        }
      });
  });

  const aiHandles = attachAiMatchEffect(s);

  createEffect(() => {
    const snap = s.snapshot();
    const prefsKey = champSelectPrefsKey();
    const opp = s.opponentOverride();
    if (snap.phase !== "champSelect" || snap.champSelect === null) {
      s.setChampSelectBundle(null);
      lastChampSelectChamp = 0;
      return;
    }
    if (snap.champSelect.localChampionId !== lastChampSelectChamp) {
      lastChampSelectChamp = snap.champSelect.localChampionId;
      if (opp !== null) {
        s.setOpponentOverride(null);
        return;
      }
    }
    const seq = ++csSeq;
    void fetchChampSelectBundle(opp)
      .then((bundle) => {
        if (seq === csSeq && prefsKey === champSelectPrefsKey()) {
          s.setChampSelectBundle(bundle);
        }
      })
      .catch((err: unknown) => {
        if (seq === csSeq) {
          s.setError(errorMessage(err));
        }
      });
  });

  return aiHandles;
}

export function attachInitialSubscriptions(s: StoreSignals): void {
  const onError = (err: unknown): void => {
    s.setError(errorMessage(err));
  };

  onMount(() => {
    let active = true;
    const unlisteners: (() => void)[] = [];

    const hydrate = <T>(promise: Promise<T>, apply: (value: T) => void): void => {
      void promise
        .then((value) => {
          if (active) {
            apply(value);
          }
        })
        .catch(onError);
    };

    const syncChannel = <T>(
      subscribe: (cb: (next: T) => void) => Promise<() => void>,
      initial: Promise<T>,
      apply: (value: T) => void,
    ): void => {
      let receivedLive = false;
      void subscribe((next) => {
        if (!active) {
          return;
        }
        receivedLive = true;
        apply(next);
      })
        .then((unlisten) => {
          if (active) {
            unlisteners.push(unlisten);
          } else {
            unlisten();
          }
        })
        .catch(onError);
      hydrate(initial, (value) => {
        if (!receivedLive) {
          apply(value);
        }
      });
    };

    syncChannel(subscribeState, fetchSnapshot(), (snap) => { s.setSnapshot(snap); });
    syncChannel(subscribeConfig, fetchConfig(), (cfg) => { s.setConfig(cfg); });
    syncChannel(subscribeOverlayStatus, fetchOverlayStatus(), (status) => { s.setOverlayStatus(status); });
    hydrate(fetchChampionNames(), (names) => { s.setChampionNames(names); });
    hydrate(fetchSecretStatus(), (secrets) => { s.setSecretStatus(secrets); });
    hydrate(fetchPatchStatus(), (patch) => { s.setPatchStatus(patch); });

    onCleanup(() => {
      active = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    });
  });
}
