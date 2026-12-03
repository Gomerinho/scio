import { For, type JSX } from "solid-js";

export interface PillOption {
  readonly value: string;
  readonly label: string;
}

export function PillSelect(props: {
  readonly ariaLabel: string;
  readonly value: string;
  readonly options: readonly PillOption[];
  readonly onChange: (value: string) => void;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <label class="relative inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border border-line bg-base-200 px-2.5 text-xs font-semibold text-base-content/70 transition-colors has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-base-content hover:text-base-content">
      {props.children()}
      <select
        class="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        aria-label={props.ariaLabel}
        onChange={(event) => { props.onChange(event.currentTarget.value); }}
      >
        <For each={props.options}>
          {(option) => (
            <option value={option.value} selected={option.value === props.value}>
              {option.label}
            </option>
          )}
        </For>
      </select>
    </label>
  );
}
