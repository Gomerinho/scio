import { For, Show, type JSX } from "solid-js";

import { t } from "./i18n";

const BLOCK = "rounded-sm bg-panel";
const LINES = ["w-1/2", "w-2/3", "w-1/3", "w-3/5", "w-2/5"] as const;

export function Skeleton(): JSX.Element {
  return (
    <div role="status" aria-label={t("Chargement…")} class="scio-skeleton">
      <div class={`h-9 w-2/3 ${BLOCK}`} />
      <ul class="mt-8 space-y-4">
        <For each={LINES}>
          {(width) => (
            <li class="flex items-center gap-4">
              <span class={`size-11 shrink-0 ${BLOCK}`} />
              <span class={`h-4 ${width} ${BLOCK}`} />
            </li>
          )}
        </For>
      </ul>
    </div>
  );
}

export function BuildPending(props: { readonly error: string | null }): JSX.Element {
  return (
    <Show when={props.error} fallback={<Skeleton />}>
      {(message) => (
        <section>
          <h2 class="text-title">{t("Le build ne s'est pas chargé")}</h2>
          <p role="alert" class="mt-2 text-error">{message()}</p>
        </section>
      )}
    </Show>
  );
}
