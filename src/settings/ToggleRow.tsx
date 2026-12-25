import { Show, type JSX } from "solid-js";

export const FIELD = "scio-field border border-frame bg-base-100";
export const BUTTON = "scio-btn";

export function Section(props: { readonly title: string; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <section class="grid gap-x-8 gap-y-3 lg:grid-cols-[200px_minmax(0,672px)]">
      <h2 class="text-lg font-semibold lg:pt-3">{props.title}</h2>
      <div class="max-w-2xl divide-y divide-line rounded-sm border border-frame bg-panel *:min-h-14 *:px-4 *:py-2 *:first:rounded-t-sm *:last:rounded-b-sm">
        {props.children()}
      </div>
    </section>
  );
}

export function FieldRow(props: {
  readonly label: string;
  readonly sub?: (() => JSX.Element) | undefined;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <div class="flex items-center gap-4">
      <div class="min-w-0 flex-1">
        {props.label}
        <Show when={props.sub}>{(sub) => <p class="mt-1 text-xs text-muted empty:hidden">{sub()()}</p>}</Show>
      </div>
      {props.children()}
    </div>
  );
}

export function Range(props: {
  readonly min: number;
  readonly max: number;
  readonly step: number;
  readonly value: number;
  readonly ariaLabel?: string;
  readonly onInput: (value: number) => void;
  readonly onCommit: (value: number) => void;
}): JSX.Element {
  return (
    <input
      type="range" min={props.min} max={props.max} step={props.step} value={props.value} class="scio-range min-w-0 flex-1" aria-label={props.ariaLabel}
      style={{ "--scio-range": String((props.value - props.min) / (props.max - props.min)) }}
      onInput={(event) => { props.onInput(Number(event.currentTarget.value)); }}
      onChange={(event) => { props.onCommit(Number(event.currentTarget.value)); }}
    />
  );
}
export function ToggleRow(props: {
  readonly label: string;
  readonly sub?: () => JSX.Element;
  readonly action?: () => JSX.Element;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
}): JSX.Element {
  return (
    <label class="flex min-h-9 items-center gap-4">
      <span class="min-w-0 flex-1">
        {props.label}
        <Show when={props.sub}>{(sub) => <span class="mt-1 block text-xs text-muted">{sub()()}</span>}</Show>
      </span>
      {props.action?.()}
      <input type="checkbox" class="scio-toggle" checked={props.checked} onChange={(event) => { props.onChange(event.currentTarget.checked); }} />
    </label>
  );
}
