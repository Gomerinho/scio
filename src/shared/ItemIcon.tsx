import { invoke } from "@tauri-apps/api/core";
import { createEffect, createMemo, createSignal, createUniqueId, For, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";

import { GameIcon } from "./GameIcon";
import { Gold } from "./Gold";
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
  const itemId = createMemo(() => props.itemId);
  createEffect(() => {
    let live = true;
    setCard(null);
    void loadCard(itemId()).then((loaded) => {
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
          class="scio-toast pointer-events-none fixed z-50 rounded-box border border-frame bg-base-100/[0.97] p-3 text-base-content shadow-[0_12px_32px_rgb(0_0_0/0.55)]"
          style={cardPosition(props.anchor)}
        >
          <div class="flex items-center gap-2">
            <GameIcon src={itemIconUrl(props.itemId)} label={name()} size={32} radius={4} title="" class="ring-1 ring-base-content/25" />
            <div class="min-w-0 space-y-1">
              <p class="truncate text-[16px] leading-none font-semibold">{name()}</p>
              <Show when={(card()?.totalGold ?? 0) > 0}>
                <Gold amount={card()?.totalGold ?? 0} role="price" class="text-[12px] leading-none" />
              </Show>
            </div>
          </div>
          <Show when={card()}>
            {(loaded) => (
              <>
                <Show when={loaded().stats.length > 0}>
                  <ul class="mt-3 grid gap-1 text-[12px] tabular-nums">
                    <For each={loaded().stats}>
                      {(line) => (
                        <li class="flex items-center gap-2">
                          <span class="grid size-4 shrink-0 place-items-center">
                            <Show when={line.kind}>{(kind) => <img src={statIconUrl(kind())} alt="" class="size-4" />}</Show>
                          </span>
                          <b class="min-w-10 font-semibold">{line.value}</b>
                          <span class="text-muted">{line.label}</span>
                        </li>
                      )}
                    </For>
                  </ul>
                </Show>
                <Show when={loaded().effects.length > 0}>
                  <div class="mt-3 grid gap-2">
                    <For each={loaded().effects}>
                      {(effect) => (
                        <div class="space-y-1">
                          <p class="flex items-baseline gap-2 text-[12px] font-semibold">
                            {effect.name}
                            <span class="text-[10px] font-normal text-muted">{effect.active ? t("Actif") : t("Passif")}</span>
                          </p>
                          <p class="text-[12px] leading-[1.45] text-base-content/80">{effect.text}</p>
                        </div>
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
