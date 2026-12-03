import { For, Show, type JSX } from "solid-js";

export interface Segment<T extends string> {
  readonly id: T;
  readonly label: string;
  readonly count?: number | undefined;
  readonly iconUrl?: string | undefined;
  readonly hint?: string | undefined;
}

export function SegmentedControl<T extends string>(props: {
  readonly segments: readonly Segment<T>[];
  readonly value: T;
  readonly ariaLabel: string;
  readonly onChange: (id: T) => void;
}): JSX.Element {
  return (
    <div role="tablist" aria-label={props.ariaLabel} class="inline-flex max-w-full shrink-0 gap-0.5 rounded-full border border-line bg-panel p-[3px]">
      <For each={props.segments}>
        {(segment) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.value === segment.id}
            title={segment.hint}
            class="inline-flex h-7 min-w-0 items-center gap-1.5 rounded-full px-[13px] text-[13px] font-semibold whitespace-nowrap transition-colors"
            classList={{
              "bg-base-300 text-base-content ring-1 ring-frame ring-inset": props.value === segment.id,
              "text-base-content/70 hover:text-base-content": props.value !== segment.id,
            }}
            onClick={() => { props.onChange(segment.id); }}
          >
            <Show when={segment.iconUrl}>
              {(src) => <img src={src()} alt="" draggable={false} class="size-4" />}
            </Show>
            <span class="truncate">{segment.label}</span>
            <Show when={segment.count !== undefined}>
              <span class="text-muted tabular-nums">{segment.count}</span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}
