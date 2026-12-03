import { Show, type JSX } from "solid-js";

import { ChampSelectTabs, isAramMode, type ChampSelectTab } from "../champ-select/ChampSelectView";
import { formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import type { ScioStore } from "../shared/store";
import type { ChampSelectBundle } from "../shared/types";
import type { Page } from "./Rail";
import { TopBar } from "./TopBar";

const PAGE_TITLES: Readonly<Record<Exclude<Page, "game">, readonly [string, string]>> = {
  explorer: ["Explorer", "Builds et matchups hors partie"],
  history: ["Historique", "Tes parties, débriefs et statistiques"],
  pool: ["Pool", "Tes champions par rôle"],
  overlay: ["Overlay", "Aperçu et réglages des widgets"],
  settings: ["Réglages", "Général, IA, raccourcis, données et mises à jour"],
};

function gameSubtitle(store: ScioStore): string | null {
  const mode = store.snapshot().gameMode;
  if (mode === null) {
    return store.snapshot().lastEventNote;
  }
  const patch = store.patchStatus()?.patch ?? "";
  return formatModeLabel(mode) + (patch === "" ? "" : ` · patch ${patch}`);
}

function pageHeading(page: Page, store: ScioStore): { readonly title: string; readonly subtitle: string | null } {
  if (page === "game") {
    return { title: formatPhaseLabel(store.snapshot().phase), subtitle: gameSubtitle(store) };
  }
  const [title, subtitle] = PAGE_TITLES[page];
  return { title: t(title), subtitle: t(subtitle) };
}

export function PageTopBar(props: {
  readonly page: Page;
  readonly store: ScioStore;
  readonly tab: ChampSelectTab;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
}): JSX.Element {
  const heading = (): { readonly title: string; readonly subtitle: string | null } => pageHeading(props.page, props.store);
  const bundle = (): ChampSelectBundle | null =>
    props.page === "game" && props.store.snapshot().champSelect !== null && !isAramMode(props.store.snapshot().gameMode)
      ? props.store.champSelectBundle()
      : null;
  return (
    <TopBar title={heading().title} subtitle={heading().subtitle} store={props.store}>
      {() => (
        <Show when={bundle()}>
          {(current) => (
            <ChampSelectTabs tab={props.tab} counterCount={current().counters.length} onSelectTab={props.onSelectTab} />
          )}
        </Show>
      )}
    </TopBar>
  );
}
