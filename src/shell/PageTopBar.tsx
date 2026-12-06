import { Show, type JSX } from "solid-js";

import { champSelectSegments, visibleTab, type ChampSelectTab } from "../champ-select/tabs";
import type { HistoryTab } from "../post-game/HistoryView";
import { formatEloLabel, formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { ChampSelectBundle } from "../shared/types";
import type { Page } from "./Rail";
import { TopBar } from "./TopBar";

const HISTORY_TABS: readonly Segment<HistoryTab>[] = [
  { id: "games", label: "Parties" },
  { id: "progress", label: "Progression" },
];

const PAGE_TITLES: Readonly<Record<Exclude<Page, "game">, readonly [string, string]>> = {
  champions: ["Champions", "Builds, counters et ton pool"],
  history: ["Historique", ""],
  overlay: ["Overlay", "Place tes widgets avant la partie"],
  settings: ["Réglages", "Application, méta et IA"],
};

function gameSubtitle(store: ScioStore): string | null {
  const mode = store.snapshot().gameMode;
  if (mode === null) {
    return store.snapshot().lastEventNote;
  }
  const patch = store.patchStatus()?.patch ?? "";
  return formatModeLabel(mode) + (patch === "" ? "" : ` · patch ${patch}`);
}

function championsSubtitle(store: ScioStore): string {
  const patch = store.patchStatus()?.patch.split(".").slice(0, 2).join(".") ?? "";
  const elo = formatEloLabel(store.config().eloBracket);
  return patch === "" ? elo : `${t("Patch")} ${patch} · ${elo}`;
}

function historySubtitle(count: number): string {
  if (count === 0) {
    return t("Tes parties, débriefs et statistiques");
  }
  return count === 1 ? t("1 partie enregistrée sur ce PC") : `${String(count)} ${t("parties enregistrées sur ce PC")}`;
}

function pageHeading(page: Page, store: ScioStore, matchCount: number): { readonly title: string; readonly subtitle: string | null } {
  if (page === "game") {
    return { title: formatPhaseLabel(store.snapshot().phase), subtitle: gameSubtitle(store) };
  }
  if (page === "history") {
    return { title: t("Historique"), subtitle: historySubtitle(matchCount) };
  }
  const [title, subtitle] = PAGE_TITLES[page];
  return { title: t(title), subtitle: page === "champions" ? championsSubtitle(store) : t(subtitle) };
}

export function PageTopBar(props: {
  readonly page: Page;
  readonly store: ScioStore;
  readonly tab: ChampSelectTab;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
  readonly historyTab: HistoryTab;
  readonly onSelectHistoryTab: (tab: HistoryTab) => void;
  readonly matchCount: number;
  readonly onEditLayout: () => void;
}): JSX.Element {
  const heading = (): { readonly title: string; readonly subtitle: string | null } => pageHeading(props.page, props.store, props.matchCount);
  const bundle = (): ChampSelectBundle | null =>
    props.page === "game" && props.store.snapshot().champSelect !== null
      ? props.store.champSelectBundle()
      : null;
  return (
    <TopBar title={heading().title} subtitle={heading().subtitle} store={props.store} onEditLayout={props.onEditLayout}>
      {() => (
        <>
        <Show when={props.page === "history" && props.matchCount > 0}>
          <SegmentedControl
            ariaLabel={t("Onglets de l'historique")}
            segments={HISTORY_TABS}
            value={props.historyTab}
            onChange={props.onSelectHistoryTab}
          />
        </Show>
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
        </>
      )}
    </TopBar>
  );
}
