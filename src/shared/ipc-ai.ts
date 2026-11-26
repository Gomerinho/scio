import { invoke } from "@tauri-apps/api/core";

import {
  devMockRequest,
  isAugmentAdviceEnvelope,
  isMatchAdviceEnvelope,
} from "./ipc-defaults";
import type {
  AugmentAdviceEnvelope,
  MatchAdviceEnvelope,
  MayhemAugmentSnapshot,
} from "./types";

function isTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export interface AiAugmentAdviceRequest {
  readonly offered: readonly MayhemAugmentSnapshot[];
  readonly picked: readonly MayhemAugmentSnapshot[];
  readonly rerollsRemaining: number;
  readonly force: boolean;
}

export function fetchAiMatchAdvice(
  targetItemId: number | null,
  force: boolean,
): Promise<MatchAdviceEnvelope | null> {
  return isTauri()
    ? invoke<MatchAdviceEnvelope>("get_ai_match_advice", { targetItemId, force })
    : devMockRequest<MatchAdviceEnvelope | null>({
        path: "/ai/match",
        method: "POST",
        fallback: null,
        guard: (v): v is MatchAdviceEnvelope | null => v === null || isMatchAdviceEnvelope(v),
        body: { targetItemId, force },
      });
}

export function fetchAiAugmentAdvice(
  req: AiAugmentAdviceRequest,
): Promise<AugmentAdviceEnvelope | null> {
  return isTauri()
    ? invoke<AugmentAdviceEnvelope>("get_ai_augment_advice", {
        offered: req.offered,
        picked: req.picked,
        rerollsRemaining: req.rerollsRemaining,
        force: req.force,
      })
    : devMockRequest<AugmentAdviceEnvelope | null>({
        path: "/ai/augments",
        method: "POST",
        fallback: null,
        guard: (v): v is AugmentAdviceEnvelope | null => v === null || isAugmentAdviceEnvelope(v),
        body: req,
      });
}
