import { For, Show, type JSX } from "solid-js";

import { formatWinRate, plainList } from "./format";
import { t } from "./i18n";
import { ItemIcon } from "./ItemIcon";
import type { BuildPage, PageAlternative, ResolvedItemRef } from "./types";

const CORE_COUNT = 3;
const SITUATION_MAX = 4;

const lowerFirst = (text: string): string => (/^\p{Lu}\p{Ll}/u.test(text) ? `${text.charAt(0).toLowerCase()}${text.slice(1)}` : text);

function insightParts(page: BuildPage): readonly string[] {
  const { pros, cons } = page.insight;
  return [...pros.slice(0, 2), ...cons.slice(0, 1).map((con) => `${t("mais")} ${lowerFirst(con)}`)];
}

function pageLabel(name: string): string {
  const [archetype = name, item] = name.split(" · ");
  if (item !== undefined) {
    return item;
  }
  const words = archetype.split(" ").map((word) => (word === "AP" || word === "AD" ? word : word.toLowerCase())).join(" ");
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`;
}

export function whyText(page: BuildPage, opponent: string | null, adaptations: readonly string[]): string | null {
  const parts = [...insightParts(page), ...(opponent === null ? [] : adaptations)].filter((part) => part.length > 0).map((part) => lowerFirst(part));
  const text = parts.join(", ");
  return text === "" ? null : `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}

export function BuildTypes(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly recommendedFor: string | null;
  readonly onSelect: (id: string) => void;
}): JSX.Element {
  const detail = (page: BuildPage, first: boolean): string =>
    [page.games > 0 ? `${formatWinRate(page.winRate)} WR` : t("Build de base, sans statistiques"), first && props.recommendedFor !== null ? `${t("conseillé contre")} ${props.recommendedFor}` : ""]
      .filter((part) => part !== "").join(", ");
  return (
    <div role="tablist" aria-label={t("Type de build")} class="flex flex-wrap gap-x-6 gap-y-3">
      <For each={props.pages}>
        {(page, idx) => (
          <button
            type="button" role="tab" aria-selected={page.id === props.activeId} title={page.name}
            class="text-left transition-colors" classList={{ "text-muted hover:text-base-content": page.id !== props.activeId }}
            onClick={() => { props.onSelect(page.id); }}
          >
            <span class="block text-title">{pageLabel(page.name)}</span>
            <span class="mt-1 block text-muted">{detail(page, idx() === 0)}</span>
          </button>
        )}
      </For>
    </div>
  );
}

export function BuildStep(props: { readonly label: string; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <div class="min-w-0">
      <h3 class="mb-2 text-muted">{props.label}</h3>
      {props.children()}
    </div>
  );
}

function situational(page: BuildPage): readonly PageAlternative[] {
  const unique = new Map(page.items.flatMap((slot) => slot.alternatives).map((alt) => [alt.item.id, alt] as const));
  return [...unique.values()].filter((alt) => alt.reason.length > 0).slice(0, SITUATION_MAX);
}

export function CoreItems(props: { readonly page: BuildPage; readonly detail?: (item: ResolvedItemRef) => JSX.Element }): JSX.Element {
  const core = (): readonly ResolvedItemRef[] => [
    ...props.page.items.slice(0, CORE_COUNT).map((slot) => slot.item),
    ...(props.page.boots === null ? [] : [props.page.boots.item]),
  ];
  return (
    <div class="grid grid-cols-4 gap-4">
      <For each={core()}>
        {(item) => (
          <div class="min-w-0">
            <ItemIcon id={item.id} name={item.name} size={64} radius={4} />
            <p class="mt-2 line-clamp-2 font-semibold" title={item.name}>{item.name}</p>
            {props.detail?.(item)}
          </div>
        )}
      </For>
    </div>
  );
}

export function StarterItems(props: { readonly items: readonly ResolvedItemRef[] }): JSX.Element {
  return (
    <Show when={props.items.length > 0}>
      <BuildStep label={t("Départ")}>
        {() => <div class="flex gap-2"><For each={props.items}>{(item) => <ItemIcon id={item.id} name={item.name} size={36} radius={4} />}</For></div>}
      </BuildStep>
    </Show>
  );
}

export function LaterItems(props: { readonly page: BuildPage }): JSX.Element {
  const later = (): readonly ResolvedItemRef[] => props.page.items.slice(CORE_COUNT).map((slot) => slot.item);
  return (
    <Show when={later().length > 0}>
      <BuildStep label={t("Ensuite")}>
        {() => <div class="flex flex-wrap gap-2"><For each={later()}>{(item) => <ItemIcon id={item.id} name={item.name} size={36} radius={4} />}</For></div>}
      </BuildStep>
    </Show>
  );
}

export function SituationItems(props: { readonly page: BuildPage; readonly label: string }): JSX.Element {
  return (
    <Show when={situational(props.page).length > 0}>
      <BuildStep label={props.label}>
        {() => (
          <ul class="grid gap-x-6 gap-y-3 @min-[560px]:grid-cols-2">
            <For each={situational(props.page)}>
              {(alt) => (
                <li class="flex min-w-0 items-center gap-3">
                  <ItemIcon id={alt.item.id} name={alt.item.name} size={36} radius={4} />
                  <span class="min-w-0">
                    <span class="block truncate font-semibold">{alt.item.name}</span>
                    <span class="line-clamp-2 text-xs text-muted">{plainList(alt.reason)}</span>
                  </span>
                </li>
              )}
            </For>
          </ul>
        )}
      </BuildStep>
    </Show>
  );
}
