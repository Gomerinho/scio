import { createUniqueId, For, Show, type JSX } from "solid-js";

import { formatPercent, formatWinRate } from "./format";
import { t } from "./i18n";
import { Icon } from "./Icon";
import { ItemIcon } from "./ItemIcon";
import type { BuildPage, ResolvedItemRef } from "./types";

const CORE_COUNT = 3;
const LOW_SAMPLE = 100;

export const coreItems = (page: BuildPage): readonly ResolvedItemRef[] => page.items.slice(0, CORE_COUNT).map((slot) => slot.item);

export function pageLabel(name: string): string {
  const [archetype = name, item] = name.split(" · ");
  if (item !== undefined) {
    return item;
  }
  const words = archetype.split(" ").map((word) => (word === "AP" || word === "AD" ? word : word.toLowerCase())).join(" ");
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`;
}

function figures(page: BuildPage): readonly string[] {
  if (page.games === 0) { return [t("Build par défaut")]; }
  if (page.games < LOW_SAMPLE) { return [t("Peu de parties")]; }
  const winRate = `${formatWinRate(page.winRate)} WR`;
  return page.pickRate > 0 ? [winRate, `${formatPercent(page.pickRate)} ${t("joué")}`] : [winRate];
}

export const pageStats = (page: BuildPage): string => figures(page).join(", ");

function tradeOffs(page: BuildPage): readonly string[] {
  const { pros, cons } = page.insight;
  return cons.length === 0 ? pros.slice(0, 2) : [...pros.slice(0, 1), ...cons.slice(0, 1)];
}

function CoreList(props: { readonly page: BuildPage; readonly shared: ReadonlySet<number> }): JSX.Element {
  return (
    <ol class="mt-4 flex gap-1 @min-[176px]:grid @min-[176px]:gap-2">
      <For each={coreItems(props.page)}>
        {(item) => (
          <li class="flex items-center gap-3">
            <ItemIcon focusable={false} id={item.id} name={item.name} size={40} radius={4} />
            <span class="hidden min-w-0 font-semibold @min-[176px]:line-clamp-2" classList={{ "text-muted": props.shared.has(item.id) }} title={item.name}>{item.name}</span>
          </li>
        )}
      </For>
    </ol>
  );
}

function FullOption(props: {
  readonly page: BuildPage;
  readonly active: BuildPage | undefined;
  readonly note: string | null;
  readonly radio: () => JSX.Element;
}): JSX.Element {
  const shared = (): ReadonlySet<number> => new Set(props.active === undefined || props.active.id === props.page.id ? [] : coreItems(props.active).map((item) => item.id));
  return (
    <>
      <span class="flex items-center gap-2">
        <span class="min-w-0 flex-1 truncate font-semibold @min-[176px]:text-lg" title={pageLabel(props.page.name)}>{pageLabel(props.page.name)}</span>
        {props.radio()}
      </span>
      <p class="text-muted" title={t("Ce WR ne compte que les parties où ces objets sont finis. Il dépasse donc souvent celui du champion.")}>{pageStats(props.page)}</p>
      <CoreList page={props.page} shared={shared()} />
      <ul class="mt-4 text-xs text-muted">
        <For each={tradeOffs(props.page)}>{(note) => <li>{note}</li>}</For>
        <li class="min-h-4 truncate font-semibold text-base-content" title={props.note ?? undefined}>{props.note}</li>
      </ul>
    </>
  );
}

export function SequenceArrow(): JSX.Element {
  return <Icon name="chevronRight" size={10} class="text-muted" />;
}

function CompactOption(props: { readonly page: BuildPage; readonly note: string | null; readonly sequence: boolean; readonly radio: () => JSX.Element }): JSX.Element {
  const lines = (): readonly string[] => [...figures(props.page).slice(0, props.note === null ? 2 : 1), ...(props.note === null ? [] : [props.note])];
  return (
    <>
      <span class="block truncate font-semibold" title={pageLabel(props.page.name)}>{pageLabel(props.page.name)}</span>
      <span class="flex items-center justify-between gap-2 text-xs text-muted">
        <span><For each={lines()}>{(line) => <span class="block">{line}</span>}</For></span>
        {props.radio()}
      </span>
      <span class="mt-2 flex items-center" classList={{ "gap-1": !props.sequence }}>
        <For each={coreItems(props.page)}>
          {(item, idx) => <><Show when={props.sequence && idx() > 0}><SequenceArrow /></Show><ItemIcon focusable={false} id={item.id} name={item.name} size={28} radius={4} /></>}
        </For>
      </span>
    </>
  );
}

export function BuildPicker(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly noteOf?: (page: BuildPage) => string | null;
  readonly compact?: boolean;
  readonly sequence?: boolean;
  readonly onSelect: (id: string) => void;
}): JSX.Element {
  const group = createUniqueId();
  const active = (): BuildPage | undefined => props.pages.find((page) => page.id === props.activeId);
  return (
    <div role="radiogroup" aria-label={t("Choix du build")} class="grid auto-cols-fr grid-flow-col gap-2">
      <For each={props.pages}>
        {(page) => {
          const checked = (): boolean => page.id === props.activeId;
          const radio = (): JSX.Element => <input type="radio" class="scio-radio" name={group} aria-label={`${pageLabel(page.name)}, ${pageStats(page)}`} checked={checked()} onChange={() => { props.onSelect(page.id); }} />;
          return (
            <label class="@container block min-w-0 cursor-pointer rounded-sm transition-colors has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-signal" classList={{ "p-4": props.compact !== true, "p-2": props.compact, "bg-base-300": checked(), "bg-panel hover:bg-base-300": !checked() }}>
              <Show when={props.compact} fallback={<FullOption page={page} active={active()} note={props.noteOf?.(page) ?? null} radio={radio} />}>
                <CompactOption page={page} note={props.noteOf?.(page) ?? null} sequence={props.sequence === true} radio={radio} />
              </Show>
            </label>
          );
        }}
      </For>
    </div>
  );
}
