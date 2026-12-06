import { Show, type JSX } from "solid-js";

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

export function FieldRow(props: {
  readonly label: () => JSX.Element;
  readonly sub?: (() => JSX.Element) | undefined;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <div class="grid min-h-[30px] grid-cols-[minmax(0,1fr)_auto] items-center gap-3.5">
      <div class="min-w-0">
        <div class="flex items-center gap-2.5 text-[13px] text-base-content">{props.label()}</div>
        <Show when={props.sub}>
          {(sub) => <p class="mt-0.5 text-xs leading-snug text-muted">{sub()()}</p>}
        </Show>
      </div>
      {props.children()}
    </div>
  );
}

export function ToggleRow(props: {
  readonly label: string;
  readonly sub?: string | undefined;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
}): JSX.Element {
  return (
    <FieldRow label={() => props.label} sub={props.sub === undefined ? undefined : () => props.sub}>
      {() => (
        <input
          type="checkbox"
          class="toggle toggle-sm"
          aria-label={props.label}
          checked={props.checked}
          onChange={(event) => { props.onChange(event.currentTarget.checked); }}
        />
      )}
    </FieldRow>
  );
}
