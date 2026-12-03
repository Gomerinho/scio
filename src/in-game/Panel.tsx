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

export function Meter(props: { readonly ratio: number; readonly tone: string }): JSX.Element {
  return (
    <div class="h-1.5 overflow-hidden rounded-full bg-base-content/10">
      <div class={`h-full rounded-full ${props.tone}`} style={{ width: `${String(Math.min(100, Math.max(0, props.ratio * 100)))}%` }} />
    </div>
  );
}

export function DamageBar(props: {
  readonly magic: number;
  readonly physical: number;
  readonly class?: string;
}): JSX.Element {
  return (
    <div class={`flex overflow-hidden rounded-full bg-base-content/60 ${props.class ?? "h-1.5"}`}>
      <div class="bg-info" style={{ width: `${String(props.magic * 100)}%` }} />
      <div class="bg-warning" style={{ width: `${String(props.physical * 100)}%` }} />
    </div>
  );
}
