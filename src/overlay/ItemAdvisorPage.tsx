import { For, Show, type JSX } from "solid-js";

import { activePage, pageSlots } from "../shared/BuildPageBoard";
import { GameIcon } from "../shared/GameIcon";
import { itemIconUrl } from "../shared/icons";
import type { BuildPage } from "../shared/types";

export function PageName(props: { readonly pages: readonly BuildPage[]; readonly activeId: string | null }): JSX.Element {
  return (
    <Show when={activePage(props.pages, props.activeId)}>
      {(page) => <span class="block truncate text-[10px] font-semibold uppercase tracking-wider text-accent">{page().name}</span>}
    </Show>
  );
}

function progressRing(highlighted: boolean, owned: boolean): string {
  if (highlighted) {
    return "ring-1 ring-primary";
  }
  return owned ? "opacity-40 ring-1 ring-frame" : "ring-1 ring-frame";
}

function ProgressIcons(props: {
  readonly page: BuildPage;
  readonly owned: ReadonlySet<number>;
  readonly targetId: number | null;
  readonly onSelectTarget: (itemId: number) => void;
}): JSX.Element {
  return (
    <div class="flex items-center gap-1">
      <For each={pageSlots(props.page)}>
        {(slot) => (
          <Show when={slot}>
            {(filled) => (
              <button
                type="button"
                title={`${filled().item.name} (clic : viser cet item)`}
                onClick={() => { props.onSelectTarget(filled().item.id); }}
              >
                <GameIcon
                  src={itemIconUrl(filled().item.id)}
                  label={filled().item.name}
                  size={22}
                  class={progressRing(filled().item.id === props.targetId, props.owned.has(filled().item.id))}
                />
              </button>
            )}
          </Show>
        )}
      </For>
    </div>
  );
}

export function PageProgress(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly owned: ReadonlySet<number>;
  readonly targetId: number | null;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSelectTarget: (itemId: number) => void;
}): JSX.Element {
  const active = (): BuildPage | null => activePage(props.pages, props.activeId);
  return (
    <Show when={active()}>
      {(page) => (
        <div class="space-y-1">
          <ProgressIcons page={page()} owned={props.owned} targetId={props.targetId} onSelectTarget={props.onSelectTarget} />
          <Show when={props.pages.length > 1}>
            <div class="flex flex-wrap gap-1" role="tablist">
              <For each={props.pages}>
                {(candidate) => (
                  <button
                    type="button"
                    role="tab"
                    aria-selected={candidate.id === page().id}
                    class="rounded-sm px-1.5 py-0.5 text-[9px] font-semibold uppercase"
                    classList={{
                      "bg-accent/25 text-accent": candidate.id === page().id,
                      "bg-base-content/10 text-base-content/70": candidate.id !== page().id,
                    }}
                    onClick={() => { props.onSelectPage(candidate.id); }}
                  >
                    {candidate.name}
                  </button>
                )}
              </For>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}
