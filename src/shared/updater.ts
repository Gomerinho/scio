import { createEffect, createSignal, onMount, type Accessor } from "solid-js";

import { checkForUpdate, fetchAppVersion, installUpdate } from "./ipc";
import { errorMessage } from "./store-effects";
import type { AppPhase, UpdateInfo, UpdateProgress } from "./types";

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

function allowsUpdate(phase: AppPhase): boolean {
  return phase === "idle" || phase === "client";
}

export function createUpdater(phase: Accessor<AppPhase>): Updater {
  const [currentVersion, setCurrentVersion] = createSignal("");
  const [available, setAvailable] = createSignal<UpdateInfo | null>(null);
  const [progress, setProgress] = createSignal<UpdateProgress | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [message, setMessage] = createSignal<string | null>(null);
  const allowed = (): boolean => allowsUpdate(phase());

  const runCheck = async (automatic: boolean): Promise<boolean> => {
    setBusy(true);
    setMessage(null);
    try {
      const info = await checkForUpdate(automatic);
      setAvailable(info);
      if (!automatic && info === null) {
        setMessage("Scio est à jour.");
      }
      return true;
    } catch (err: unknown) {
      if (!automatic) {
        setMessage(errorMessage(err));
      }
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

  onMount(() => {
    void fetchAppVersion().then(setCurrentVersion);
  });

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

  return {
    currentVersion,
    available,
    progress,
    busy,
    message,
    allowed,
    check: async () => { await runCheck(false); },
    install,
  };
}
