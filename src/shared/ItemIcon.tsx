import { invoke } from "@tauri-apps/api/core";
import { createEffect, createSignal, createUniqueId, For, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";

import { GameIcon } from "./GameIcon";
import { t } from "./i18n";
import { itemIconUrl, statIconUrl } from "./icons";
import { isTauriRuntime } from "./ipc";
import type { ItemCard } from "./meta-types";

const CARD_WIDTH = 272;
const GAP = 8;
const HOVER_DELAY_MS = 250;

interface Anchor {
  readonly top: number;
  readonly bottom: number;
  readonly left: number;
}

const cards = new Map<number, Promise<ItemCard | null>>();
const cardClosers = new Set<() => void>();

export function closeItemCards(): void {
  for (const close of cardClosers) { close(); }
}

function fetchItemCard(id: number): Promise<ItemCard | null> {
  return isTauriRuntime() ? invoke<ItemCard | null>("get_item_card", { id }) : Promise.resolve(null);
}

function loadCard(id: number): Promise<ItemCard | null> {
  let pending = cards.get(id);
  if (pending === undefined) {
    pending = fetchItemCard(id)
      .catch(() => null)
      .then((card) => {
        if (card === null || (card.stats.length === 0 && card.effects.length === 0)) {
          cards.delete(id);
        }
        return card;
      });
    cards.set(id, pending);
  }
  return pending;
}

function cardPosition(anchor: Anchor): JSX.CSSProperties {
  const left = Math.max(GAP, Math.min(anchor.left, window.innerWidth - CARD_WIDTH - GAP));
  const vertical = anchor.top > window.innerHeight / 2
    ? { bottom: `${String(window.innerHeight - anchor.top + GAP)}px` }
    : { top: `${String(anchor.bottom + GAP)}px` };
  return { left: `${String(left)}px`, width: `${String(CARD_WIDTH)}px`, ...vertical };
}

function ItemCardPopup(props: { readonly domId: string; readonly itemId: number; readonly name: string; readonly anchor: Anchor }): JSX.Element {
  const [card, setCard] = createSignal<ItemCard | null>(null);
  createEffect(() => {
    let live = true;
    setCard(null);
    void loadCard(props.itemId).then((loaded) => {
      if (live) {
        setCard(loaded);
      }
    });
    onCleanup(() => {
      live = false;
    });
  });
  const name = (): string => card()?.name ?? props.name;
  return (
    <Show when={name().length > 0}>
      <Portal>
        <div
          id={props.domId}
          role="tooltip"
          class="pointer-events-none fixed z-50 rounded-[10px] border border-frame bg-base-200 px-3.5 py-3 text-base-content shadow-[0_12px_32px_rgb(0_0_0/0.55)]"
          style={cardPosition(props.anchor)}
        >
          <div class="flex items-baseline justify-between gap-2">
            <span class="text-[14px] font-semibold">{name()}</span>
            <Show when={(card()?.totalGold ?? 0) > 0}>
              <span class="text-[13px] font-semibold text-gold tabular-nums">{card()?.totalGold.toLocaleString("fr-FR")}</span>
            </Show>
          </div>
          <Show when={card()}>
            {(loaded) => (
              <>
                <Show when={loaded().stats.length > 0}>
                  <ul class="mt-2.5 grid gap-1 text-[12.5px] tabular-nums">
                    <For each={loaded().stats}>
                      {(line) => (
                        <li class="flex items-center gap-2">
                          <span class="grid size-4 shrink-0 place-items-center">
                            <Show when={line.kind}>{(kind) => <img src={statIconUrl(kind())} alt="" class="size-4" />}</Show>
                          </span>
                          <b class="min-w-10 font-semibold">{line.value}</b>
                          <span class="text-base-content/70">{line.label}</span>
                        </li>
                      )}
                    </For>
                  </ul>
                </Show>
                <Show when={loaded().effects.length > 0}>
                  <div class="mt-2.5 grid gap-2 border-t border-line pt-2.5">
                    <For each={loaded().effects}>
                      {(effect) => (
                        <p class="text-[12px] leading-[1.45] text-base-content/65">
                          <span class="mb-px flex items-baseline gap-1.5 text-[12.5px] font-semibold text-base-content">
                            {effect.name}
                            <span class="text-[10px] tracking-[0.12em] text-muted uppercase">{effect.active ? t("Actif") : t("Passif")}</span>
                          </span>
                          {effect.text}
                        </p>
                      )}
                    </For>
                  </div>
                </Show>
              </>
            )}
          </Show>
        </div>
      </Portal>
    </Show>
  );
}

export function ItemIcon(props: {
  readonly id: number;
  readonly name?: string;
  readonly size: number;
  readonly radius?: number;
  readonly class?: string;
  readonly focusable?: boolean;
}): JSX.Element {
  const domId = createUniqueId();
  let trigger: HTMLSpanElement | undefined;
  const [anchor, setAnchor] = createSignal<Anchor | null>(null);
  const label = (): string => props.name ?? "";
  const open = (): void => {
    const rect = trigger?.getBoundingClientRect();
    setAnchor(rect === undefined ? null : { top: rect.top, bottom: rect.bottom, left: rect.left });
  };
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  const openLater = (): void => {
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(open, HOVER_DELAY_MS);
  };
  const close = (): void => {
    clearTimeout(hoverTimer);
    setAnchor(null);
  };
  cardClosers.add(close);
  onCleanup(() => {
    clearTimeout(hoverTimer);
    cardClosers.delete(close);
  });
  return (
    <span
      ref={(el) => { trigger = el; }}
      class="inline-flex shrink-0 rounded-lg focus-visible:outline-1 focus-visible:outline-base-content"
      tabIndex={props.focusable === false ? undefined : 0}
      aria-label={props.focusable === false ? undefined : label()}
      aria-describedby={anchor() === null ? undefined : domId}
      onMouseEnter={openLater}
      onMouseLeave={close}
      onFocus={open}
      onBlur={close}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          close();
        }
      }}
    >
      <GameIcon src={itemIconUrl(props.id)} label={label()} size={props.size} radius={props.radius} title="" class={props.class} />
      <Show when={anchor()}>{(rect) => <ItemCardPopup domId={domId} itemId={props.id} name={label()} anchor={rect()} />}</Show>
    </span>
  );
}
