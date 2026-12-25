import { For, Show, type JSX } from "solid-js";

import { coreItems, pageLabel, pageStats } from "./BuildPicker";
import { plainList } from "./format";
import { t } from "./i18n";
import { ItemIcon } from "./ItemIcon";
import type { BuildPage, PageAlternative, ResolvedItemRef } from "./types";

const SITUATION_MAX = 4;

export function SoloBuild(props: { readonly page: BuildPage }): JSX.Element {
  return (
    <>
      <div>
        <h2 class="text-title">{pageLabel(props.page.name)}</h2>
        <p class="mt-1 text-muted">{pageStats(props.page)}</p>
      </div>
      <div class="grid grid-cols-4 gap-4">
        <For each={[...coreItems(props.page), ...(props.page.boots === null ? [] : [props.page.boots.item])]}>
          {(item) => (
            <div class="min-w-0">
              <ItemIcon id={item.id} name={item.name} size={64} radius={4} />
              <p class="mt-2 line-clamp-2 font-semibold" title={item.name}>{item.name}</p>
            </div>
          )}
        </For>
      </div>
    </>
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

function ItemRow(props: { readonly label: string; readonly items: readonly ResolvedItemRef[] }): JSX.Element {
  return (
    <Show when={props.items.length > 0}>
      <BuildStep label={props.label}>
        {() => <div class="flex flex-wrap gap-2"><For each={props.items}>{(item) => <ItemIcon id={item.id} name={item.name} size={36} radius={4} />}</For></div>}
      </BuildStep>
    </Show>
  );
}

export function StarterItems(props: { readonly items: readonly ResolvedItemRef[] }): JSX.Element {
  return <ItemRow label={t("Départ")} items={props.items} />;
}

export function BootsItem(props: { readonly page: BuildPage }): JSX.Element {
  return <ItemRow label={t("Bottes")} items={props.page.boots === null ? [] : [props.page.boots.item]} />;
}

export function LaterItems(props: { readonly page: BuildPage }): JSX.Element {
  return <ItemRow label={t("Ensuite")} items={props.page.items.slice(coreItems(props.page).length).map((slot) => slot.item)} />;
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
