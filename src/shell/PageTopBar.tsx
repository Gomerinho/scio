import { Show, type JSX } from "solid-js";

import { champSelectSegments, visibleTab, type ChampSelectTab } from "../champ-select/tabs";
import { formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { SegmentedControl } from "../shared/SegmentedControl";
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
  readonly onEditLayout: () => void;
}): JSX.Element {
  const heading = (): { readonly title: string; readonly subtitle: string | null } => pageHeading(props.page, props.store);
  const bundle = (): ChampSelectBundle | null =>
    props.page === "game" && props.store.snapshot().champSelect !== null
      ? props.store.champSelectBundle()
      : null;
  return (
    <TopBar title={heading().title} subtitle={heading().subtitle} store={props.store} onEditLayout={props.onEditLayout}>
      {() => (
        <Show when={bundle()}>
          {(current) => {
            const segments = (): ReturnType<typeof champSelectSegments> =>
              champSelectSegments(props.store.snapshot().gameMode, current(), props.store.draftCoach());
            return (
              <SegmentedControl
                ariaLabel={t("Onglets de la sélection")}
                segments={segments()}
                value={visibleTab(segments(), props.tab)}
                onChange={props.onSelectTab}
              />
            );
          }}
        </Show>
      )}
    </TopBar>
  );
}
