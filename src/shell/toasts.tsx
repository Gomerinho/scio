import { createRoot, createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon, type IconName } from "../shared/Icon";
import type { ScioStore } from "../shared/store";
import { TipLayer } from "../shared/tip";
import type { AppConfig } from "../shared/types";

export type ToastTone = "success" | "info" | "error";

interface ToastAction {
  readonly label: string;
  readonly run: () => void;
}

interface Toast {
  readonly id: number;
  readonly tone: ToastTone;
  readonly text: string;
  readonly action: ToastAction | null;
}

const MAX_TOASTS = 3;
const DURATIONS: Readonly<Record<ToastTone, number | null>> = { success: 4000, info: 8000, error: null };
const ICONS: Readonly<Record<ToastTone, readonly [IconName, string]>> = {
  success: ["check", "text-success"],
  info: ["live", "text-base-content"],
  error: ["alert", "text-error"],
};

const [toasts, setToasts] = createRoot(() => createSignal<readonly Toast[]>([]));
const timers = new Map<number, ReturnType<typeof setTimeout>>();
let nextId = 0;

function dismiss(id: number): void {
  clearTimeout(timers.get(id));
  timers.delete(id);
  setToasts((list) => list.filter((toast) => toast.id !== id));
}

function startTimer(id: number, tone: ToastTone): void {
  clearTimeout(timers.get(id));
  const duration = DURATIONS[tone];
  if (duration !== null) {
    timers.set(id, setTimeout(() => { dismiss(id); }, duration));
  }
}

export function dismissToast(id: number): void {
  dismiss(id);
}

export function pushToast(tone: ToastTone, text: string, action: ToastAction | null = null): number {
  const existing = toasts().find((toast) => toast.text === text);
  if (existing !== undefined) {
    startTimer(existing.id, existing.tone);
    return existing.id;
  }
  nextId += 1;
  const id = nextId;
  const overflow = toasts().slice(0, Math.max(0, toasts().length + 1 - MAX_TOASTS));
  for (const old of overflow) {
    dismiss(old.id);
  }
  setToasts((list) => [...list, { id, tone, text, action }]);
  startTimer(id, tone);
  return id;
}

function ToastCard(props: { readonly toast: Toast }): JSX.Element {
  const icon = (): readonly [IconName, string] => ICONS[props.toast.tone];
  return (
    <div
      role={props.toast.tone === "error" ? "alert" : "status"}
      class="scio-toast pointer-events-auto flex items-center gap-3 rounded-sm bg-base-300 px-4 py-3"
    >
      <Icon name={icon()[0]} size={14} class={icon()[1]} />
      <span class="min-w-0 flex-1">{props.toast.text}</span>
      <Show when={props.toast.action}>
        {(action) => (
          <button
            type="button"
            class="font-semibold underline decoration-muted underline-offset-4 hover:decoration-base-content"
            onClick={() => {
              action().run();
              dismiss(props.toast.id);
            }}
          >
            {action().label}
          </button>
        )}
      </Show>
      <button
        type="button"
        aria-label={t("Fermer")}
        class="text-muted hover:text-base-content"
        onClick={() => { dismiss(props.toast.id); }}
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  );
}

export async function saveSettings(store: ScioStore, next: AppConfig): Promise<void> {
  await store.updateConfig(next);
  if (store.error() === null) {
    pushToast("success", t("Réglage enregistré"));
  }
}

export function Toasts(): JSX.Element {
  return (
    <>
      <div class="pointer-events-none absolute top-2 right-6 z-20 flex w-80 flex-col gap-2 lg:right-8">
        <For each={toasts()}>{(toast) => <ToastCard toast={toast} />}</For>
      </div>
      <TipLayer />
    </>
  );
}
