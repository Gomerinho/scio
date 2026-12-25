import { createRoot, createSignal, onCleanup, Show, type JSX } from "solid-js";

const WIDTH = 288;
const GAP = 16;

interface Tip { readonly x: number; readonly y: number; readonly body: () => JSX.Element }
interface PointerPosition { readonly clientX: number; readonly clientY: number }
interface TipHandlers { readonly onPointerMove: (event: PointerPosition) => void; readonly onPointerLeave: () => void }

const [tip, setTip] = createRoot(() => createSignal<Tip | null>(null));

export function tipOn(body: () => JSX.Element): TipHandlers {
  let shown = false;
  const hide = (): void => {
    if (shown) { setTip(null); }
    shown = false;
  };
  onCleanup(hide);
  return {
    onPointerMove: (event) => { shown = true; setTip({ x: event.clientX, y: event.clientY, body }); },
    onPointerLeave: hide,
  };
}

function position(at: Tip): JSX.CSSProperties {
  const horizontal = at.x + GAP + WIDTH > window.innerWidth
    ? { right: `${String(window.innerWidth - at.x + GAP)}px` }
    : { left: `${String(at.x + GAP)}px` };
  const vertical = at.y > window.innerHeight * 0.7
    ? { bottom: `${String(window.innerHeight - at.y + GAP)}px` }
    : { top: `${String(at.y + GAP)}px` };
  return { "max-width": `${String(WIDTH)}px`, ...horizontal, ...vertical };
}

export function TipLayer(): JSX.Element {
  return (
    <Show when={tip()}>
      {(current) => (
        <div class="pointer-events-none fixed z-50 rounded-sm border border-frame bg-base-200 px-3 py-2 text-sm" style={position(current())}>
          {current().body()}
        </div>
      )}
    </Show>
  );
}
