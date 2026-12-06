import { Show, type JSX } from "solid-js";

import { champSelectSegments, visibleTab, type ChampSelectTab } from "../champ-select/tabs";
import { OverlayControls } from "../overlay/OverlayControls";
import { HISTORY_TABS, type HistoryTab } from "../post-game/HistoryView";
import { formatEloLabel, formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { ChampSelectBundle } from "../shared/types";
import type { Page } from "./Rail";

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
    <header class="flex h-14 shrink-0 items-center gap-[18px] border-b border-line pr-5 pl-7">
      <h1 class="scio-label shrink-0 text-[11px] text-base-content">{heading().title}</h1>
      <Show when={heading().subtitle}>{(subtitle) => <span class="min-w-0 truncate text-[13px] text-muted">{subtitle()}</span>}</Show>
      <div class="shrink-0">
        <Show when={props.page === "history" && props.matchCount > 0}>
          <SegmentedControl ariaLabel={t("Onglets de l'historique")} segments={HISTORY_TABS} value={props.historyTab} onChange={props.onSelectHistoryTab} />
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
      </div>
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
