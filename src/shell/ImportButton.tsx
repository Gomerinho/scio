import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";

export interface ImportAction {
  readonly label: string;
  readonly run: () => void;
}

interface KeyPress {
  readonly key: string;
}

function closeOnEscape(close: () => void): (event: KeyPress) => void {
  return (event) => {
    if (event.key === "Escape") {
      close();
    }
  };
}

export function ImportButton(props: {
  readonly busy: boolean;
  readonly actions: readonly ImportAction[];
  readonly onImportAll: () => void;
}): JSX.Element {
  const [open, setOpen] = createSignal(false);
  createEffect(() => {
    if (!open()) {
      return;
    }
    const onKey = closeOnEscape(() => { setOpen(false); });
    document.addEventListener("keydown", onKey);
    onCleanup(() => { document.removeEventListener("keydown", onKey); });
  });
  return (
    <div class="relative flex shrink-0">
      <button
        type="button"
        class="inline-flex h-9 items-center gap-2 rounded-l-full bg-signal pr-3.5 pl-4 text-sm font-bold text-signal-ink transition-[filter] hover:brightness-110 disabled:opacity-50"
        disabled={props.busy}
        onClick={() => { props.onImportAll(); }}
      >
        <Icon name="download" size={16} />
        {t("Tout importer")}
      </button>
      <button
        type="button"
        class="inline-flex h-9 w-8 items-center justify-center rounded-r-full border-l border-signal-ink/25 bg-signal text-signal-ink transition-[filter] hover:brightness-110 disabled:opacity-50"
        aria-label={t("Choisir quoi importer")}
        aria-haspopup="menu"
        aria-expanded={open()}
        disabled={props.busy}
        onClick={() => { setOpen(!open()); }}
      >
        <Icon name="chevronDown" size={14} />
      </button>
      <Show when={open()}>
        <div class="fixed inset-0 z-30" onClick={() => { setOpen(false); }} />
        <div
          role="menu"
          class="absolute right-0 bottom-full z-40 mb-2 w-64 rounded-xl border border-frame bg-base-300 p-1.5 shadow-lg"
        >
          <For each={props.actions}>
            {(action) => (
              <button
                type="button"
                role="menuitem"
                class="flex w-full items-center rounded-lg px-3 py-2 text-left text-[13px] font-semibold hover:bg-base-200 disabled:opacity-50"
                disabled={props.busy}
                onClick={() => { setOpen(false); action.run(); }}
              >
                {action.label}
              </button>
            )}
          </For>
          <p class="px-3 pt-1.5 pb-1 text-[11px] leading-snug text-muted">
            {t("Import uniquement sur ton clic, conforme aux règles Riot")}
          </p>
        </div>
      </Show>
    </div>
  );
}
