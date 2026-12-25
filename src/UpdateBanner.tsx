import { Show, type JSX } from "solid-js";

import { formatPercent } from "./shared/format";
import { Icon, type IconName } from "./shared/Icon";
import type { UpdateProgress } from "./shared/types";
import type { Updater } from "./shared/store";

type BannerTone = "warning" | "error" | "info";
const TEXTS: Readonly<Record<BannerTone, string>> = { warning: "text-warning", error: "text-error", info: "text-info" };

export function Banner(props: { readonly tone: BannerTone; readonly icon: IconName; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <div
      role={props.tone === "info" ? "status" : "alert"}
      class="flex flex-wrap items-center gap-3 rounded-sm bg-panel px-4 py-3"
    >
      <Icon name={props.icon} size={16} class={TEXTS[props.tone]} />
      {props.children()}
    </div>
  );
}

function formatProgress(progress: UpdateProgress): string {
  if (progress.total === null || progress.total === 0) {
    return `${(progress.downloaded / 1_048_576).toFixed(1)} Mo`;
  }
  return formatPercent(progress.downloaded / progress.total);
}

export function UpdateBanner(props: { readonly updater: Updater }): JSX.Element {
  return (
    <Show when={props.updater.available()}>
      {(info) => (
        <Banner tone="info" icon="download">
          {() => (
            <>
              <span>
                Scio <span class="font-semibold">v{info().version}</span> est disponible
                <span class="text-muted"> (actuelle : v{info().currentVersion})</span>
              </span>
              <Show when={props.updater.progress()}>
                {(progress) => <span class="text-muted">Téléchargement… {formatProgress(progress())}</span>}
              </Show>
              <Show when={!props.updater.allowed()}>
                <span class="text-warning">Installation possible après la partie</span>
              </Show>
              <Show when={props.updater.message()}>
                {(msg) => <span class="text-error">{msg()}</span>}
              </Show>
              <button
                type="button"
                class="btn ml-auto bg-base-300 hover:brightness-125"
                disabled={props.updater.busy() || !props.updater.allowed()}
                onClick={() => void props.updater.install()}
              >
                Mettre à jour et redémarrer
              </button>
            </>
          )}
        </Banner>
      )}
    </Show>
  );
}
