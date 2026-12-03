import { For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { formatPhaseLabel } from "../shared/format";
import { isEditableTarget } from "../shared/hotkeys";
import { t } from "../shared/i18n";
import { Icon, type IconName } from "../shared/Icon";
import type { AppPhase } from "../shared/types";

export type Page = "game" | "explorer" | "history" | "pool" | "overlay" | "settings";

const NAV: readonly (readonly [Page, IconName, string])[] = [
  ["game", "live", "Partie"],
  ["explorer", "explore", "Explorer"],
  ["history", "history", "Historique"],
  ["pool", "pool", "Pool"],
  ["overlay", "overlay", "Overlay"],
];

const PAGES: readonly Page[] = [...NAV.map(([page]) => page), "settings"];

function shortcutDigit(page: Page): string {
  return String(PAGES.indexOf(page) + 1);
}

interface NavKeyEvent {
  readonly code: string;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
  readonly target: EventTarget | null;
  readonly preventDefault: () => void;
}

function pageForShortcut(event: NavKeyEvent): Page | undefined {
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey || isEditableTarget(event.target)) {
    return undefined;
  }
  const digit = /^(?:Digit|Numpad)(\d)$/u.exec(event.code)?.[1];
  return digit === undefined ? undefined : PAGES[Number(digit) - 1];
}

function navListener(onSelect: (page: Page) => void): (event: NavKeyEvent) => void {
  return (event) => {
    const page = pageForShortcut(event);
    if (page !== undefined) {
      event.preventDefault();
      onSelect(page);
    }
  };
}

function useNavShortcuts(onSelect: (page: Page) => void): void {
  onMount(() => {
    const listener = navListener(onSelect);
    window.addEventListener("keydown", listener);
    onCleanup(() => { window.removeEventListener("keydown", listener); });
  });
}

function RailEntry(props: {
  readonly page: Page;
  readonly icon: IconName;
  readonly label: string;
  readonly active: boolean;
  readonly live: boolean;
  readonly onSelect: (page: Page) => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="relative flex h-14 w-[58px] flex-col items-center justify-center gap-[5px] rounded-xl text-[11px] font-semibold transition-colors"
      classList={{
        "bg-base-200 text-base-content ring-1 ring-line ring-inset": props.active,
        "text-muted hover:text-base-content": !props.active,
      }}
      aria-current={props.active ? "page" : undefined}
      aria-keyshortcuts={`Control+${shortcutDigit(props.page)}`}
      title={`${t(props.label)} · Ctrl+${shortcutDigit(props.page)}`}
      onClick={() => { props.onSelect(props.page); }}
    >
      <Icon name={props.icon} size={20} />
      {t(props.label)}
      <Show when={props.live}>
        <span class="absolute top-2 right-3.5 h-1.5 w-1.5 rounded-full bg-success" />
      </Show>
    </button>
  );
}

export function Rail(props: {
  readonly page: Page;
  readonly phase: AppPhase;
  readonly isMock: boolean;
  readonly version: string;
  readonly onSelect: (page: Page) => void;
}): JSX.Element {
  useNavShortcuts((page) => { props.onSelect(page); });
  const entry = (page: Page, icon: IconName, label: string): JSX.Element => (
    <RailEntry
      page={page}
      icon={icon}
      label={label}
      active={props.page === page}
      live={page === "game" && (props.phase === "champSelect" || props.phase === "inGame")}
      onSelect={props.onSelect}
    />
  );
  return (
    <aside class="flex flex-col items-center gap-1 border-r border-line py-3.5">
      <span class="mt-0.5 mb-[18px] font-display text-[34px] leading-none font-bold tracking-[-0.05em] select-none" title="Scio">s</span>
      <For each={NAV}>{([page, icon, label]) => entry(page, icon, label)}</For>
      <div class="flex-1" />
      {entry("settings", "settings", "Réglages")}
      <div class="mt-2.5 flex flex-col items-center gap-[3px] text-[11px] text-muted" title={formatPhaseLabel(props.phase)}>
        <span class="flex items-center gap-1.5">
          <span
            class="h-1.5 w-1.5 rounded-full"
            classList={{ "bg-success": props.phase !== "idle", "bg-base-content/30": props.phase === "idle" }}
          />
          <span classList={{ "text-warning": props.isMock }}>{props.isMock ? "Mock" : "Client"}</span>
        </span>
        <Show when={props.version !== ""}>
          <span class="tabular-nums">v{props.version}</span>
        </Show>
      </div>
    </aside>
  );
}
