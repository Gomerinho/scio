import type { JSX } from "solid-js";

export function ToggleRow(props: {
  readonly label: string;
  readonly checked: boolean;
  readonly onChange: (checked: boolean) => void;
}): JSX.Element {
  return (
    <label class="flex cursor-pointer items-center justify-between gap-3">
      <span class="text-[13px] text-base-content/85">{props.label}</span>
      <input
        type="checkbox"
        class="toggle toggle-sm"
        checked={props.checked}
        onChange={(event) => { props.onChange(event.currentTarget.checked); }}
      />
    </label>
  );
}
