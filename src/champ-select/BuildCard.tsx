import { For, Show, type JSX } from "solid-js";

import { BootsItem, LaterItems, SituationItems, StarterItems } from "../shared/BuildParts";
import { BuildPicker, coreItems, pageLabel, pageStats, SequenceArrow } from "../shared/BuildPicker";
import { activePage, matchedPage } from "../shared/format";
import { t } from "../shared/i18n";
import { ItemIcon } from "../shared/ItemIcon";
import type { BuildChoice, BuildPage, ChampSelectBundle } from "../shared/types";

function CoreLine(props: { readonly page: BuildPage }): JSX.Element {
  return (
    <div>
      <h2 class="text-lg font-semibold">{pageLabel(props.page.name)}</h2>
      <p class="text-xs text-muted">{pageStats(props.page)}</p>
      <ol class="mt-3 grid grid-cols-3 gap-2">
        <For each={coreItems(props.page)}>
          {(item, idx) => (
            <li class="min-w-0">
              <span class="flex items-center gap-2">
                <ItemIcon id={item.id} name={item.name} size={48} radius={4} />
                <Show when={idx() < coreItems(props.page).length - 1}><span class="mx-auto"><SequenceArrow /></span></Show>
              </span>
              <span class="mt-1 block truncate" title={item.name}>{item.name}</span>
            </li>
          )}
        </For>
      </ol>
    </div>
  );
}

export function BuildCard(props: {
  readonly bundle: ChampSelectBundle;
  readonly buildChoice: BuildChoice;
  readonly onSelectPage: (pageId: string) => void;
}): JSX.Element {
  const page = (): BuildPage | null => activePage(props.bundle.buildPages, props.buildChoice.pageId);
  const noteOf = (entry: BuildPage): string | null => {
    const { pageId, remembered } = props.buildChoice;
    if (!remembered || matchedPage(props.bundle.buildPages, pageId)?.id !== entry.id) { return null; }
    return entry.id === pageId ? t("Ton build gardé") : t("Proche de ton choix");
  };
  return (
    <Show when={page()} fallback={<p class="text-muted">{t("Pas encore de build pour ce champion à ce rôle.")}</p>}>
      {(active) => (
        <>
          <Show when={props.bundle.buildPages.length > 1} fallback={<CoreLine page={active()} />}>
            <BuildPicker compact sequence pages={props.bundle.buildPages} activeId={active().id} noteOf={noteOf} onSelect={props.onSelectPage} />
          </Show>
          <div class="flex flex-wrap gap-x-8 gap-y-4">
            <StarterItems items={active().starterItems.length > 0 ? active().starterItems : props.bundle.starterItems} />
            <BootsItem page={active()} />
            <LaterItems page={active()} />
          </div>
        </>
      )}
    </Show>
  );
}

export function Situations(props: { readonly bundle: ChampSelectBundle; readonly buildChoice: BuildChoice }): JSX.Element {
  return (
    <Show when={activePage(props.bundle.buildPages, props.buildChoice.pageId)}>
      {(active) => <div class="@container empty:hidden"><SituationItems page={active()} label={t("Selon la partie")} /></div>}
    </Show>
  );
}
