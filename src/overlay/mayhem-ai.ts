import { createEffect, createSignal, type Accessor } from "solid-js";

import { fetchAiAugmentAdvice } from "../shared/ipc-ai";
import type {
  AiProvider,
  AugmentAdvice,
  AugmentAdviceEnvelope,
  MayhemAugmentSnapshot,
} from "../shared/types";

export interface MayhemAiController {
  readonly advice: () => AugmentAdvice | null;
  readonly loading: Accessor<boolean>;
  readonly requestManual: () => void;
}

interface MayhemAiDeps {
  readonly provider: () => AiProvider;
  readonly offered: () => readonly MayhemAugmentSnapshot[];
  readonly picked: () => readonly MayhemAugmentSnapshot[];
  readonly rerolls: () => number;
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
    if (provider === "off" || offered.length === 0 || (!force && offered.length < 3)) {
      seq += 1;
      setEnvelope(null);
      return;
    }
    const currentSeq = ++seq;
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

  createEffect(() => {
    deps.provider();
    deps.offered();
    deps.picked();
    deps.rerolls();
    runFetch(false);
  });

  return {
    advice: () => indicativeAugmentAdvice(envelope()),
    loading,
    requestManual: () => {
      runFetch(true);
    },
  };
}
