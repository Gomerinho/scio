import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import { isTauriRuntime } from "./ipc";
import { DEFAULT_BUILD_CHOICE, devMockRequest, isBuildChoice } from "./ipc-defaults";
import type { BuildChoice } from "./types";

const BUILD_CHOICE_EVENT = "scio://build-choice";

export function fetchBuildChoice(): Promise<BuildChoice> {
  return isTauriRuntime()
    ? invoke<BuildChoice>("get_build_choice")
    : devMockRequest({ path: "/build-choice", method: "GET", fallback: DEFAULT_BUILD_CHOICE, guard: isBuildChoice });
}

export function saveBuildChoice(choice: BuildChoice): Promise<BuildChoice> {
  return isTauriRuntime()
    ? invoke<BuildChoice>("set_build_choice", { choice })
    : devMockRequest({ path: "/build-choice", method: "POST", fallback: choice, guard: isBuildChoice, body: choice });
}

export function subscribeBuildChoice(onChoice: (choice: BuildChoice) => void): Promise<UnlistenFn> {
  return isTauriRuntime() ? listen<BuildChoice>(BUILD_CHOICE_EVENT, (ev) => { onChoice(ev.payload); }) : Promise.resolve(() => {});
}
