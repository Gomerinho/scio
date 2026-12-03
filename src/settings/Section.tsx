import type { JSX } from "solid-js";

export function Section(props: {
  readonly title: string;
  readonly aside?: () => JSX.Element;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <section class="scio-panel flex flex-col gap-3.5 p-4">
      <header class="flex items-center justify-between gap-2">
        <h2 class="scio-label">{props.title}</h2>
        {props.aside?.()}
      </header>
      {props.children()}
    </section>
  );
}
