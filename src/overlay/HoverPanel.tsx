import { createSignal, onMount, type JSX } from "solid-js";

export function HoverPanel(props: { readonly class: string; readonly renderBody: () => JSX.Element }): JSX.Element {
  const [placement, setPlacement] = createSignal("top-full left-0");
  let panelRef: HTMLDivElement | undefined;

  onMount(() => {
    const anchor = panelRef?.offsetParent?.getBoundingClientRect();
    if (anchor !== undefined) {
      const vertical = anchor.top < window.innerHeight / 2 ? "top-full" : "bottom-full";
      const horizontal = anchor.left + anchor.width / 2 < window.innerWidth / 2 ? "left-0" : "right-0";
      setPlacement(`${vertical} ${horizontal}`);
    }
  });

  return (
    <div
      ref={(el) => { panelRef = el; }}
      class={`scio-surface absolute z-10 rounded-box px-2 py-1.5 ${placement()} ${props.class}`}
    >
      {props.renderBody()}
    </div>
  );
}
