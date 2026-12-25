import { Show, type JSX } from "solid-js";

export function Section(props: { readonly title: string; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <section class="grid gap-x-8 gap-y-4 lg:grid-cols-[200px_minmax(0,600px)]">
      <h2 class="text-lg font-semibold">{props.title}</h2>
      <div class="space-y-4">{props.children()}</div>
    </section>
  );
}

export function FieldRow(props: {
  readonly label: () => JSX.Element;
  readonly sub?: (() => JSX.Element) | undefined;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <div class="grid min-h-9 grid-cols-[minmax(0,1fr)_auto] items-center gap-4">
      <div class="min-w-0">
        <div class="flex items-center gap-3">{props.label()}</div>
        <Show when={props.sub}>{(sub) => <p class="mt-1 text-xs text-muted empty:hidden">{sub()()}</p>}</Show>
      </div>
      {props.children()}
    </div>
  );
}

export function StackedField(props: { readonly label: string; readonly aside?: string | number; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <label class="block">
      <span class="mb-2 flex items-center justify-between gap-4">
        {props.label}
        <span class="text-muted">{props.aside}</span>
      </span>
      {props.children()}
    </label>
  );
}

export function Range(props: {
  readonly min: number;
  readonly max: number;
  readonly step: number;
  readonly value: number;
  readonly onInput: (value: number) => void;
  readonly onCommit: (value: number) => void;
}): JSX.Element {
  return (
    <input
      type="range" min={props.min} max={props.max} step={props.step} value={props.value} class="scio-range"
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
