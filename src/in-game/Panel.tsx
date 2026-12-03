import { Show, type JSX } from "solid-js";

export function PanelHeader(props: { readonly title: string; readonly aside?: () => JSX.Element }): JSX.Element {
  return (
    <header class="flex items-center gap-3 border-b border-line px-4 py-2.5">
      <h2 class="scio-label shrink-0 whitespace-nowrap">{props.title}</h2>
      <Show when={props.aside}>
        {(aside) => <div class="ml-auto flex min-w-0 items-center gap-2 text-xs text-muted">{aside()()}</div>}
      </Show>
    </header>
  );
}
