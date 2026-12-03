import { Show, type JSX } from "solid-js";

export function WhyLine(props: { readonly text: string }): JSX.Element {
  const split = (): number => props.text.indexOf(" : ");
  return (
    <p class="px-4 pt-2.5 text-xs leading-relaxed text-base-content/70">
      <Show when={split() >= 0} fallback={<span class="font-semibold text-signal">{props.text}</span>}>
        <b class="font-semibold text-signal">{props.text.slice(0, split())}</b>
        {` : ${props.text.slice(split() + 3)}`}
      </Show>
    </p>
  );
}
