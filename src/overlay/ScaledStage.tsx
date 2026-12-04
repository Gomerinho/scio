import { createSignal, onCleanup, onMount, type Accessor, type JSX } from "solid-js";

export const STAGE_WIDTH = 1280;
export const STAGE_HEIGHT = 720;

export function ScaledStage(props: { readonly children: (scale: Accessor<number>) => JSX.Element }): JSX.Element {
  const [scale, setScale] = createSignal(1);
  let host: HTMLDivElement | undefined;

  onMount(() => {
    if (host === undefined) {
      return;
    }
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) {
        setScale(entry.contentRect.width / STAGE_WIDTH);
      }
    });
    observer.observe(host);
    onCleanup(() => { observer.disconnect(); });
  });

  return (
    <div
      ref={(el) => { host = el; }}
      class="w-full overflow-hidden rounded-box border border-line bg-panel"
      style={{ height: `${String(STAGE_HEIGHT * scale())}px` }}
    >
      <div
        class="origin-top-left"
        style={{ width: `${String(STAGE_WIDTH)}px`, height: `${String(STAGE_HEIGHT)}px`, transform: `scale(${String(scale())})` }}
      >
        {props.children(scale)}
      </div>
    </div>
  );
}
