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
      class="flex h-9 w-full items-center gap-2.5 rounded-lg px-2 text-left text-sm font-semibold hover:bg-base-300"
      onClick={() => { props.onPick(props.name); }}
    >
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={24} round />
      <span class="min-w-0 flex-1 truncate">{props.name}</span>
      <span class="shrink-0 text-[11.5px] font-medium text-muted">{props.hint?.()}</span>
    </button>
  );
}

export function ComboHeading(props: { readonly label: string }): JSX.Element {
  return <p class="scio-label px-2 pt-2 pb-1">{props.label}</p>;
}

export function ChampionCombo(props: {
  readonly names: readonly string[];
  readonly placeholder: string;
  readonly ariaLabel: string;
  readonly leading: () => JSX.Element;
  readonly align: "left" | "right";
  readonly autoFocus?: boolean;
  readonly hint: (name: string) => JSX.Element;
  readonly idle: (pick: (name: string) => void) => JSX.Element;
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
  const pick = (name: string): void => {
    close();
    input?.blur();
    props.onPick(name);
  };
  onMount(() => {
    if (props.autoFocus === true) {
      input?.focus();
    }
  });
  return (
    <div class="relative shrink-0 max-[999px]:w-[180px]" classList={{ "w-[250px]": props.align === "left", "w-[220px]": props.align === "right" }} onFocusOut={(event) => { if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) { close(); } }}>
      <label class="flex h-[38px] items-center gap-[9px] rounded-[10px] border bg-panel pr-2.5 pl-1.5" classList={{ "border-frame": !open(), "border-base-content/30": open() }}>
        {props.leading()}
        <input
          ref={(el) => { input = el; }}
          type="text"
          value={query()}
          placeholder={props.placeholder}
          aria-label={props.ariaLabel}
          autocomplete="off"
          spellcheck={false}
          class="min-w-0 flex-1 bg-transparent text-sm font-semibold outline-none placeholder:text-base-content/70"
          onFocus={() => { setOpen(true); }}
          onInput={(event) => { setQuery(event.currentTarget.value); }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              close();
              input?.blur();
            } else if (event.key === "Enter" && results()[0] !== undefined) {
              pick(results()[0] ?? "");
            }
          }}
        />
        <Icon name="search" size={16} class="text-muted" />
      </label>
      <Show when={open()}>
        <div
          class="absolute top-11 z-20 w-[330px] rounded-xl border border-frame bg-base-200 p-1.5"
          classList={{ "left-0": props.align === "left", "right-0": props.align === "right" }}
          onMouseDown={(event) => { event.preventDefault(); }}
        >
          <Show when={query().trim() !== ""} fallback={props.idle(pick)}>
            <Show when={results().length > 0} fallback={<p class="px-2 py-2 text-sm text-muted">{t("Aucun champion")}</p>}>
              <For each={results()}>{(name) => <ComboRow name={name} hint={() => props.hint(name)} onPick={pick} />}</For>
            </Show>
          </Show>
        </div>
      </Show>
    </div>
  );
}
