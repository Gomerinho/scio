import { createEffect, createMemo, createSignal, on, type Accessor } from "solid-js";

import { fetchAiAugmentAdvice } from "../shared/ipc";
import type {
  AiProvider,
  AugmentAdvice,
  AugmentAdviceEnvelope,
  MayhemAugmentSnapshot,
} from "../shared/types";

const MAX_AUGMENT_CALLS = 8;

export interface MayhemAiController {
  readonly advice: () => AugmentAdvice | null;
  readonly fallbackReason: () => string | null;
  readonly exhausted: () => boolean;
  readonly loading: Accessor<boolean>;
  readonly requestManual: () => void;
}

interface MayhemAiDeps {
  readonly provider: () => AiProvider;
  readonly prefsKey: () => string;
  readonly offered: () => readonly MayhemAugmentSnapshot[];
  readonly picked: () => readonly MayhemAugmentSnapshot[];
  readonly rerolls: () => number;
  readonly pauseAuto: () => boolean;
}

function indicativeAugmentAdvice(envelope: AugmentAdviceEnvelope | null): AugmentAdvice | null {
  if (envelope === null) {
    return null;
  }
  const adv = envelope.advice;
  return adv.source !== "localHeuristic" && adv.confidence >= 0.6 ? adv : null;
}

export function createMayhemAiController(deps: MayhemAiDeps): MayhemAiController {
  const [envelope, setEnvelope] = createSignal<AugmentAdviceEnvelope | null>(null);
  const [loading, setLoading] = createSignal(false);
  let seq = 0;

  const runFetch = (force: boolean): void => {
    const offered = deps.offered();
    const provider = deps.provider();
    const currentSeq = ++seq;
    setLoading(false);
    if (provider === "off" || offered.length === 0) {
      setEnvelope(null);
      return;
    }
    if (!force && (offered.length < 3 || deps.pauseAuto() || offered.some((aug) => aug.id.length === 0))) {
      return;
    }
    setLoading(force);
    void fetchAiAugmentAdvice({
      offered,
      picked: deps.picked(),
      rerollsRemaining: deps.rerolls(),
      force,
    })
      .then((res) => {
        if (currentSeq === seq) {
          setEnvelope(res);
        }
      })
      .catch(() => {})
      .finally(() => {
        if (currentSeq === seq) {
          setLoading(false);
        }
      });
  };

  const requestKey = createMemo(() =>
    JSON.stringify([deps.provider(), deps.prefsKey(), deps.offered(), deps.picked(), deps.rerolls()]));
  const pauseAuto = createMemo(() => deps.pauseAuto());
  createEffect(on([requestKey, pauseAuto], () => { runFetch(false); }));

  return {
    advice: () => indicativeAugmentAdvice(envelope()),
    fallbackReason: () => {
      const env = envelope();
      return env?.advice.source === "localHeuristic" ? env.budget.fallbackReason : null;
    },
    exhausted: () => (envelope()?.budget.augmentCallsUsed ?? 0) >= MAX_AUGMENT_CALLS,
    loading,
    requestManual: () => {
      runFetch(true);
    },
  };
}
