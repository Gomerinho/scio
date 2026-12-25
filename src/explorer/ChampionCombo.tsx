import { createSignal, For, onMount, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";

const RESULT_LIMIT = 7;

function matchRank(name: string, needle: string): number {
  const lower = name.toLowerCase();
  if (lower === needle) {
    return 0;
  }
  return lower.startsWith(needle) ? 1 : 2;
}

export function ComboRow(props: {
  readonly name: string;
  readonly hint?: () => JSX.Element;
  readonly onPick: (name: string) => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="flex w-full items-center gap-3 rounded-sm px-2 py-1 text-left font-semibold scio-hover"
      onClick={() => { props.onPick(props.name); }}
    >
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={32} round />
      <span class="min-w-0 flex-1 truncate">{props.name}</span>
      <span class="shrink-0 text-xs font-normal text-muted">{props.hint?.()}</span>
    </button>
  );
}

export function ComboHeading(props: { readonly label: string }): JSX.Element {
  return <p class="px-2 pt-3 pb-1 text-xs text-muted">{props.label}</p>;
}

export function ChampionCombo(props: {
  readonly names: readonly string[];
  readonly placeholder: string;
  readonly ariaLabel: string;
  readonly align: "left" | "right";
  readonly autoFocus?: boolean;
  readonly hint: (name: string) => JSX.Element;
  readonly idle?: (pick: (name: string) => void, close: () => void) => JSX.Element;
  readonly onPick: (name: string) => void;
  readonly onDismiss?: () => void;
}): JSX.Element {
  const [query, setQuery] = createSignal("");
  const [open, setOpen] = createSignal(false);
  let input: HTMLInputElement | undefined;
  const results = (): readonly string[] => {
    const needle = query().trim().toLowerCase();
    return needle === "" ? [] : props.names.filter((name) => name.toLowerCase().includes(needle)).toSorted((x, y) => matchRank(x, needle) - matchRank(y, needle)).slice(0, RESULT_LIMIT);
  };
  const close = (): void => {
    setOpen(false);
    setQuery("");
    props.onDismiss?.();
  };
  const leave = (): void => {
    close();
    input?.blur();
  };
  const pick = (name: string): void => {
    leave();
    props.onPick(name);
  };
  onMount(() => {
    if (props.autoFocus === true) {
      input?.focus();
    }
  });
  return (
    <div class="relative w-[160px] shrink-0" onFocusOut={(event) => { if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) { close(); } }}>
      <label class="flex h-9 items-center gap-2 rounded-sm border border-line px-3" classList={{ "bg-panel": !open(), "bg-base-300": open() }}>
        <Icon name="search" size={16} class="text-muted" />
        <input
          ref={(el) => { input = el; }}
          type="text"
          value={query()}
          placeholder={props.placeholder}
          aria-label={props.ariaLabel}
          autocomplete="off"
          spellcheck={false}
          class="min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted"
          onFocus={() => { setOpen(true); }}
          onInput={(event) => { setQuery(event.currentTarget.value); }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              leave();
            } else if (event.key === "Enter" && results()[0] !== undefined) {
              pick(results()[0] ?? "");
            }
          }}
        />
      </label>
      <Show when={open() && (props.idle !== undefined || query().trim() !== "")}>
        <div
          class="absolute top-10 z-20 w-[320px] rounded-sm border border-frame bg-base-200 p-2"
          classList={{ "left-0": props.align === "left", "right-0": props.align === "right" }}
          onMouseDown={(event) => { event.preventDefault(); }}
        >
          <Show when={query().trim() !== ""} fallback={props.idle?.(pick, leave)}>
            <Show when={results().length > 0} fallback={<p class="px-2 py-2 text-muted">{t("Aucun champion")}</p>}>
              <For each={results()}>{(name) => <ComboRow name={name} hint={() => props.hint(name)} onPick={pick} />}</For>
            </Show>
          </Show>
        </div>
      </Show>
    </div>
  );
}
