import { Show, type JSX } from "solid-js";

import type { UpdateProgress } from "./shared/types";
import type { Updater } from "./shared/updater";

function formatProgress(progress: UpdateProgress): string {
  if (progress.total === null || progress.total === 0) {
    return `${(progress.downloaded / 1_048_576).toFixed(1)} Mo`;
  }
  return `${String(Math.round((progress.downloaded / progress.total) * 100))} %`;
}

export function UpdateBanner(props: { readonly updater: Updater }): JSX.Element {
  return (
    <Show when={props.updater.available()}>
      {(info) => (
        <div role="status" class="mx-5 mb-2 flex flex-wrap items-center gap-3 rounded-sm border border-accent/40 bg-accent/10 px-3 py-2 text-sm">
          <span>
            Scio <span class="font-semibold">v{info().version}</span> est disponible
            <span class="text-muted"> (actuelle : v{info().currentVersion})</span>
          </span>
          <Show when={props.updater.progress()}>
            {(progress) => <span class="tabular-nums text-muted">Téléchargement… {formatProgress(progress())}</span>}
          </Show>
          <Show when={!props.updater.allowed()}>
            <span class="text-xs text-warning">Installation possible après la partie</span>
          </Show>
          <Show when={props.updater.message()}>
            {(msg) => <span class="text-xs text-error">{msg()}</span>}
          </Show>
          <button
            type="button"
            class="btn btn-xs btn-accent ml-auto"
            disabled={props.updater.busy() || !props.updater.allowed()}
            onClick={() => void props.updater.install()}
          >
            Mettre à jour et redémarrer
          </button>
        </div>
      )}
    </Show>
  );
}
