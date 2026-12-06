import { For, Show, type JSX } from "solid-js";

import { Icon, type IconName } from "./Icon";

export interface Segment<T extends string> {
  readonly id: T;
  readonly label: string;
  readonly count?: number | undefined;
  readonly iconUrl?: string | undefined;
  readonly icon?: IconName | undefined;
  readonly hint?: string | undefined;
}

export function SegmentedControl<T extends string>(props: {
  readonly segments: readonly Segment<T>[];
  readonly value: T;
  readonly ariaLabel: string;
  readonly iconOnlyIdle?: boolean;
  readonly dense?: boolean;
  readonly onChange: (id: T) => void;
}): JSX.Element {
  const iconOnly = (segment: Segment<T>): boolean =>
    props.iconOnlyIdle === true && segment.iconUrl !== undefined && props.value !== segment.id;
  return (
    <div role="tablist" aria-label={props.ariaLabel} class="inline-flex max-w-full shrink-0 gap-0.5 rounded-full border border-line bg-panel p-[3px]">
      <For each={props.segments}>
        {(segment) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.value === segment.id}
            title={segment.hint ?? (iconOnly(segment) ? segment.label : undefined)}
            aria-label={iconOnly(segment) ? segment.label : undefined}
            class="inline-flex min-w-0 items-center gap-1.5 rounded-full font-semibold whitespace-nowrap transition-colors"
            classList={{
              "h-7 text-[13px]": props.dense !== true,
              "h-[26px] text-[12.5px]": props.dense === true,
              "px-[13px]": props.dense !== true && !iconOnly(segment),
              "px-2": props.dense !== true && iconOnly(segment),
              "px-[11px] max-[999px]:px-2": props.dense === true && !iconOnly(segment),
              "px-[7px] max-[999px]:px-1.5": props.dense === true && iconOnly(segment),
              "bg-base-300 text-base-content ring-1 ring-frame ring-inset": props.value === segment.id,
              "text-base-content/70 hover:text-base-content": props.dense !== true && props.value !== segment.id,
              "text-muted hover:text-base-content": props.dense === true && props.value !== segment.id,
            }}
            onClick={() => { props.onChange(segment.id); }}
          >
            <Show when={segment.iconUrl}>
              {(src) => (
                <img
                  src={src()}
                  alt=""
                  draggable={false}
                  class={props.dense === true ? "size-[15px]" : "size-4"}
                  classList={{ "opacity-80": props.dense === true && props.value !== segment.id }}
                />
              )}
            </Show>
            <Show when={segment.icon}>{(name) => <Icon name={name()} size={14} />}</Show>
            <Show when={!iconOnly(segment)}>
              <span class="truncate">{segment.label}</span>
            </Show>
            <Show when={segment.count !== undefined}>
              <span class="text-muted tabular-nums">{segment.count}</span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}

const LAYOUT_MODES: readonly Segment<"rift" | "aram">[] = [{ id: "rift", label: "Faille" }, { id: "aram", label: "ARAM" }];

export function ModeSwitch(props: { readonly aram: boolean; readonly onChange: (aram: boolean) => void }): JSX.Element {
  return <SegmentedControl ariaLabel="Mode" segments={LAYOUT_MODES} value={props.aram ? "aram" : "rift"} onChange={(mode) => { props.onChange(mode === "aram"); }} />;
}
