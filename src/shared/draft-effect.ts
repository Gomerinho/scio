import { createEffect, createMemo, type Accessor, type Setter } from "solid-js";

import { fetchDraftCoach } from "./ipc-draft";
import type { AppConfig, AppSnapshot, DraftCoach, PoolRoleKey } from "./types";

export interface DraftEffectSignals {
  readonly snapshot: Accessor<AppSnapshot>;
  readonly config: Accessor<AppConfig>;
  readonly opponentOverride: Accessor<string | null>;
  readonly roleOverride: Accessor<PoolRoleKey | null>;
  readonly setDraftCoach: Setter<DraftCoach | null>;
}

function draftKey(s: DraftEffectSignals): string | null {
  const snap = s.snapshot();
  const cs = snap.champSelect;
  if (snap.phase !== "champSelect" || cs === null) {
    return null;
  }
  const names = (picks: typeof cs.allies): string => picks.map((p) => p.champion).join(",");
  return [
    snap.gameMode ?? "",
    String(cs.localChampionId),
    cs.assignedRole,
    String(cs.detectedOpponentId ?? ""),
    s.opponentOverride() ?? "",
    s.roleOverride() ?? "",
    names(cs.allies),
    names(cs.enemies),
    cs.bans.join(","),
    cs.bench.join(","),
    JSON.stringify(s.config().championPool),
    s.config().eloBracket,
  ].join("|");
}

export function attachDraftEffect(s: DraftEffectSignals): void {
  let seq = 0;
  const key = createMemo(() => draftKey(s));

  createEffect(() => {
    const current = key();
    const opp = s.opponentOverride();
    const role = s.roleOverride();
    const mine = ++seq;
    if (current === null) {
      s.setDraftCoach(null);
      return;
    }
    void fetchDraftCoach(opp, role)
      .then((coach) => {
        if (mine === seq) {
          s.setDraftCoach(coach);
        }
      })
      .catch(() => {
        if (mine === seq) {
          s.setDraftCoach(null);
        }
      });
  });
}
