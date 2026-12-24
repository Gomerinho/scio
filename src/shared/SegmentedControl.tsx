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
  readonly onChange: (id: T) => void;
}): JSX.Element {
  const iconOnly = (segment: Segment<T>): boolean =>
    props.iconOnlyIdle === true && segment.iconUrl !== undefined && props.value !== segment.id;
  return (
    <div role="tablist" aria-label={props.ariaLabel} class="scio-seg">
      <For each={props.segments}>
        {(segment) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.value === segment.id}
            title={segment.hint ?? (iconOnly(segment) ? segment.label : undefined)}
            aria-label={iconOnly(segment) ? segment.label : undefined}
            onClick={() => { props.onChange(segment.id); }}
          >
            <Show when={segment.iconUrl}>
              {(src) => (
                <img src={src()} alt="" draggable={false} class="size-4" />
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

export function Tabs<T extends string>(props: {
  readonly segments: readonly Segment<T>[];
  readonly value: T;
  readonly ariaLabel: string;
  readonly onChange: (id: T) => void;
}): JSX.Element {
  return (
    <div role="tablist" aria-label={props.ariaLabel} class="flex min-w-0 gap-6 text-sm font-semibold whitespace-nowrap">
      <For each={props.segments}>
        {(segment) => (
          <button
            type="button" role="tab" aria-selected={props.value === segment.id} title={segment.hint}
            class="h-8 transition-colors" classList={{ "text-muted hover:text-base-content": props.value !== segment.id }}
            onClick={() => { props.onChange(segment.id); }}
          >
            {segment.label}
            <Show when={segment.count !== undefined}><span class="ml-1 font-normal text-muted">{segment.count}</span></Show>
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
