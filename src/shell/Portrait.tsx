import { createRoot, createSignal, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";

import { championLoadingUrl } from "../shared/icons";

const NAME_PX = 56;
const GLYPH_EM: readonly (readonly [RegExp, number])[] = [[/[iljI'.]/u, 0.42], [/[frt]/u, 0.6], [/[mwMW]/u, 1.3], [/[A-Z\d]/u, 0.96]];
const OTHER_GLYPH_EM = 0.78;

const [slot, setSlot] = createRoot(() => createSignal<HTMLElement | null>(null));

export function PortraitSlot(): JSX.Element {
  return <div ref={(el) => { setSlot(el); }} class="grid min-h-0 shrink-0 empty:hidden" />;
}

function wordEm(word: string): number {
  return Array.from(word).reduce((total, glyph) => total + (GLYPH_EM.find(([pattern]) => pattern.test(glyph))?.[1] ?? OTHER_GLYPH_EM), 0);
}

function nameSize(name: string): string {
  const widest = Math.max(1, ...name.split(" ").map((word) => wordEm(word)));
  return `min(${String(NAME_PX)}px, calc(100cqw / ${widest.toFixed(2)}))`;
}

export function PortraitName(props: { readonly name: string }): JSX.Element {
  return <p class="font-display text-hero" style={{ "font-size": nameSize(props.name) }}>{props.name}</p>;
}

export function Portrait(props: { readonly champion: string | null; readonly dim?: boolean; readonly children: () => JSX.Element }): JSX.Element {
  const art = (): string | null => (props.champion === null ? null : championLoadingUrl(props.champion));
  return (
    <Show when={slot()}>
      {(mount) => (
        <Portal mount={mount()}>
          <aside class="@container-[size] relative h-full w-[clamp(248px,30vw,440px)] overflow-hidden">
            <div class="relative h-[min(100%,calc(207cqw+72px))] overflow-hidden">
              <Show when={art()}>
                {(src) => (
                  <img
                    src={src()} alt="" draggable={false} class="absolute top-[-32px] left-[-7%] w-[114%] max-w-none"
                    classList={{ "brightness-50 grayscale": props.dim === true }}
                  />
                )}
              </Show>
              <div class="absolute inset-x-0 bottom-0 bg-[linear-gradient(0deg,var(--color-base-100)_calc(100%-260px),transparent)] px-6 pb-8 before:block before:h-45">
                <div class="@container">{props.children()}</div>
              </div>
            </div>
          </aside>
        </Portal>
      )}
    </Show>
  );
}
