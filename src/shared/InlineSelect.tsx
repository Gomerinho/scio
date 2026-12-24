import { For, type JSX } from "solid-js";

import { Icon } from "./Icon";

export function InlineSelect<T extends string>(props: {
  readonly label: string;
  readonly value: T | null;
  readonly text: string;
  readonly options: readonly { readonly id: T; readonly label: string }[];
  readonly onChange: (id: T) => void;
}): JSX.Element {
  return (
    <label class="relative inline-flex items-center gap-1 font-semibold text-base-content has-focus-visible:outline-2 has-focus-visible:outline-signal">
      {props.text}
      <Icon name="chevronDown" size={12} />
      <select
        class="absolute inset-0 cursor-pointer appearance-none opacity-0" aria-label={props.label} title={props.label}
        onChange={(event) => {
          const picked = props.options.find((option) => option.id === event.currentTarget.value);
          if (picked !== undefined) { props.onChange(picked.id); }
        }}
      >
        <For each={props.options}>{(option) => <option value={option.id} selected={option.id === props.value}>{option.label}</option>}</For>
      </select>
    </label>
  );
}
