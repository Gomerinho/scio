import { Show, type JSX } from "solid-js";

import { activePage } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { AdaptedRunePage, ChampSelectBundle, ChampSelectState } from "../shared/types";

type ImportState = "missing" | "done" | "changed";

const LABELS: Readonly<Record<ImportState, string>> = { missing: "À importer", done: "En place", changed: "Modifié depuis" };

export function runesState(cs: ChampSelectState, rune: AdaptedRunePage | null): ImportState {
  const imported = cs.importedRunes;
  if (rune === null || imported === null || imported.championId !== cs.localChampionId) { return "missing"; }
  const wanted = [...rune.page.selectedPerkIds, ...rune.page.statShardIds];
  return wanted.join() === imported.perkIds.join() ? "done" : "changed";
}

export function itemSetState(cs: ChampSelectState, bundle: ChampSelectBundle, pageId: string | null): ImportState {
  if (!cs.itemSetImported) { return "missing"; }
  return activePage(bundle.buildPages, pageId)?.id === activePage(bundle.buildPages, cs.itemSetPageId)?.id ? "done" : "changed";
}

export function spellsState(cs: ChampSelectState, spells: readonly [number, number]): ImportState {
  return spells.join() === cs.spells.join() ? "done" : "missing";
}

export function ImportItem(props: { readonly label: string; readonly state: ImportState }): JSX.Element {
  return (
    <div class="whitespace-nowrap">
      <p class="font-semibold">{props.label}</p>
      <p class="flex items-center gap-1 text-xs" classList={{ "text-muted": props.state === "missing", "text-success": props.state === "done", "text-warning": props.state === "changed" }}>
        <Show when={props.state !== "missing"}><Icon name={props.state === "done" ? "check" : "reroll"} size={12} /></Show>
        {t(LABELS[props.state])}
      </p>
    </div>
  );
}
