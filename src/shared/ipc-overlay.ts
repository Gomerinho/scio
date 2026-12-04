import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauriRuntime, mockSnapPost } from "./ipc";
import { devMockRequest, isMatchDecision } from "./ipc-defaults";
import type { AppSnapshot, InGameState, MatchDecision } from "./types";

const FLASH_TIMER_EVENT = "scio://flash-timer";

export function subscribeFlashTimer(onRole: (roleIndex: number) => void): Promise<UnlistenFn> {
  return isTauriRuntime()
    ? listen<number>(FLASH_TIMER_EVENT, (event) => { onRole(event.payload); })
    : Promise.resolve(() => {});
}

export function copyText(text: string): Promise<void> {
  return isTauriRuntime() ? invoke("copy_text", { text }) : navigator.clipboard.writeText(text);
}

export function toggleMockCombat(): Promise<AppSnapshot> {
  return isTauriRuntime() ? invoke<AppSnapshot>("mock_toggle_combat") : mockSnapPost("/mock/combat");
}

export interface OverlayPreview {
  readonly state: InGameState;
  readonly decision: MatchDecision;
}

function isOverlayPreview(value: unknown): value is OverlayPreview | null {
  return value === null || (typeof value === "object" && "state" in value && "decision" in value && isMatchDecision(value.decision));
}

export function fetchOverlayPreview(aram: boolean): Promise<OverlayPreview | null> {
  return isTauriRuntime()
    ? invoke<OverlayPreview | null>("get_overlay_preview", { aram })
    : devMockRequest({ path: "/overlay/preview", method: "POST", fallback: null, guard: isOverlayPreview, body: { aram } });
}
