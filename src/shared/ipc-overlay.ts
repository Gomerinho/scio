import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauriRuntime, mockSnapPost } from "./ipc";
import type { AppSnapshot } from "./types";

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
