import { Show, type JSX } from "solid-js";

import { champSelectSegments, visibleTab, type ChampSelectTab } from "../champ-select/ChampSelectView";
import type { HistoryTab } from "../post-game/HistoryView";
import { formatEloLabel, formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { Tabs, type Segment } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { ChampSelectBundle } from "../shared/types";
import { OverlayControls } from "./OverlayControls";
import type { Page } from "./Rail";

const HISTORY_TABS: readonly Segment<HistoryTab>[] = [
  { id: "games", label: "Parties" },
  { id: "progress", label: "Progression" },
  { id: "profiles", label: "Profils" },
];

const PAGE_TITLES: Readonly<Record<Exclude<Page, "game">, string>> = {
  champions: "Champions", history: "Historique", overlay: "Overlay", settings: "Réglages",
};
function gameSubtitle(store: ScioStore): string | null {
  const mode = store.snapshot().gameMode;
  if (mode === null) { return store.snapshot().lastEventNote; }
  const patch = store.patchStatus()?.patch ?? "";
  return formatModeLabel(mode) + (patch === "" ? "" : `, patch ${patch}`);
}

function pageHeading(page: Page, store: ScioStore): { readonly title: string; readonly subtitle: string | null } {
  if (page === "game") { return { title: formatPhaseLabel(store.snapshot().phase), subtitle: gameSubtitle(store) }; }
  const title = t(PAGE_TITLES[page]);
  if (page !== "champions") { return { title, subtitle: null }; }
  const patch = store.patchStatus()?.patch.split(".").slice(0, 2).join(".") ?? "";
  const elo = formatEloLabel(store.config().eloBracket);
  return { title, subtitle: patch === "" ? elo : `${t("Patch")} ${patch}, ${elo}` };
}

export function PageTopBar(props: {
  readonly page: Page;
  readonly store: ScioStore;
  readonly tab: ChampSelectTab;
  readonly onSelectTab: (tab: ChampSelectTab) => void;
  readonly historyTab: HistoryTab;
  readonly onSelectHistoryTab: (tab: HistoryTab) => void;
  readonly onEditLayout: () => void;
}): JSX.Element {
  const heading = (): { readonly title: string; readonly subtitle: string | null } => pageHeading(props.page, props.store);
  const bundle = (): ChampSelectBundle | null =>
    props.page === "game" && props.store.snapshot().champSelect !== null ? props.store.champSelectBundle() : null;
  return (
    <header class="flex h-14 shrink-0 items-center gap-6 px-6 lg:px-8">
      <h1 class="shrink-0 text-sm font-semibold" classList={{ "sr-only": props.page === "history" || bundle() !== null }}>{heading().title}</h1>
      <Show when={bundle() === null ? heading().subtitle : null}>{(subtitle) => <span class="min-w-0 truncate text-sm text-muted">{subtitle()}</span>}</Show>
      <Show when={props.page === "history"}>
        <Tabs ariaLabel={t("Onglets de l'historique")} segments={HISTORY_TABS} value={props.historyTab} onChange={props.onSelectHistoryTab} />
      </Show>
      <Show when={bundle()}>
        {(current) => {
          const segments = (): ReturnType<typeof champSelectSegments> =>
            champSelectSegments(props.store.snapshot().gameMode, current(), props.store.draftCoach());
          return (
            <Tabs ariaLabel={t("Onglets de la sélection")} segments={segments()} value={visibleTab(segments(), props.tab)} onChange={props.onSelectTab} />
          );
        }}
      </Show>
      <div class="ml-auto shrink-0">
        <OverlayControls
          status={props.store.overlayStatus()}
          hotkeys={props.store.config().hotkeys}
          onToggleOverlay={() => void props.store.toggleOverlay()}
          onSetMode={(mode) => {
            void props.store.setOverlayMode(mode);
            if (mode === "edit") { props.onEditLayout(); }
          }}
        />
      </div>
    </header>
  );
}
