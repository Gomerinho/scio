import { Show, type JSX } from "solid-js";

import { formatPercent } from "./shared/format";
import { Icon, type IconName } from "./shared/Icon";
import type { UpdateProgress } from "./shared/types";
import type { Updater } from "./shared/updater";

type BannerTone = "warning" | "error" | "info";
const BORDERS: Readonly<Record<BannerTone, string>> = { warning: "border-l-warning", error: "border-l-error", info: "border-l-info" };
const TEXTS: Readonly<Record<BannerTone, string>> = { warning: "text-warning", error: "text-error", info: "text-info" };

export function Banner(props: { readonly tone: BannerTone; readonly icon: IconName; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <div
      role={props.tone === "info" ? "status" : "alert"}
      class={`flex flex-wrap items-center gap-2.5 rounded-[10px] border border-line border-l-[3px] bg-panel px-3 py-2 text-[13px] ${BORDERS[props.tone]}`}
    >
      <Icon name={props.icon} size={14} class={TEXTS[props.tone]} />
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
                class="btn btn-sm ml-auto"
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
