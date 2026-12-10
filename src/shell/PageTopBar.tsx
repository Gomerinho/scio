import { Show, type JSX } from "solid-js";

import { champSelectSegments, visibleTab, type ChampSelectTab } from "../champ-select/ChampSelectView";
import type { HistoryTab } from "../post-game/HistoryView";
import { formatEloLabel, formatModeLabel, formatPhaseLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon, type IconName } from "../shared/Icon";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { ChampSelectBundle, HotkeyConfig, OverlayInteractionMode, OverlayStatus, OverlayVisibilityState } from "../shared/types";
import type { Page } from "./Rail";

const HISTORY_TABS: readonly Segment<HistoryTab>[] = [
  { id: "games", label: "Parties" },
  { id: "progress", label: "Progression" },
  { id: "profiles", label: "Profils" },
];

const PAGE_TITLES: Readonly<Record<Exclude<Page, "game">, readonly [string, string]>> = {
  champions: ["Champions", "Builds, counters et ton pool"],
  history: ["Historique", ""],
  overlay: ["Overlay", "Place tes widgets avant la partie"],
  settings: ["Réglages", "Application, méta et IA"],
};
const VISIBILITY_INFO: Readonly<Record<OverlayVisibilityState, readonly [string, string]>> = {
  visible: ["affiché", "Overlay affiché"],
  preview: ["aperçu", "Overlay en aperçu"],
  waitingForGameFocus: ["en attente", "Overlay en attente du jeu (fenêtré sans bordure)"],
  hidden: ["masqué", "Overlay masqué"],
};

function IconToggle(props: { readonly label: string; readonly icon: IconName; readonly active: boolean; readonly title: string; readonly onClick: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-label={props.label}
      aria-pressed={props.active}
      title={props.title}
      class="grid h-[34px] w-[34px] place-items-center rounded-[10px] border transition-colors"
      classList={{
        "border-base-content bg-base-content text-base-100": props.active,
        "border-line bg-panel text-base-content/70 hover:text-base-content": !props.active,
      }}
      onClick={() => { props.onClick(); }}
    >
      <Icon name={props.icon} size={14} />
    </button>
  );
}

function OverlayControls(props: {
  readonly status: OverlayStatus;
  readonly hotkeys: HotkeyConfig;
  readonly onToggleOverlay: () => void;
  readonly onSetMode: (mode: OverlayInteractionMode) => void;
}): JSX.Element {
  const mode = (): OverlayInteractionMode => props.status.mode;
  const on = (): boolean => props.status.visibility !== "hidden";
  return (
    <div class="flex items-center gap-2">
      <button
        type="button"
        aria-label="Overlay en jeu"
        aria-pressed={on()}
        title={`${VISIBILITY_INFO[props.status.visibility][1]} — afficher ou masquer`}
        class="inline-flex h-[34px] items-center gap-[9px] rounded-[10px] border border-line bg-panel pr-2 pl-2.5 text-[13px] font-semibold"
        onClick={() => { props.onToggleOverlay(); }}
      >
        <span class="relative h-[18px] w-[30px] shrink-0 rounded-full border border-frame bg-base-300">
          <span
            class="absolute top-[2px] h-3 w-3 rounded-full transition-[left]"
            classList={{
              "left-[13px]": on(), "left-[2px] bg-muted": !on(),
              "bg-base-content": on() && props.status.visibility !== "waitingForGameFocus",
              "bg-warning": props.status.visibility === "waitingForGameFocus",
            }}
          />
        </span>
        Overlay
        <span class="font-medium text-muted">{VISIBILITY_INFO[props.status.visibility][0]}</span>
        <kbd class="scio-kbd">{props.hotkeys.toggleOverlay}</kbd>
      </button>
      <IconToggle
        label="Interactif"
        icon="pointer"
        active={mode() === "interactive"}
        title={`Interactif (${props.hotkeys.interactiveUnlock}) — déplie tous les widgets et active la saisie clavier. Échap pour reverrouiller.`}
        onClick={() => { props.onSetMode(mode() === "interactive" ? "locked" : "interactive"); }}
      />
      <IconToggle
        label="Disposer"
        icon="move"
        active={mode() === "edit"}
        title={`Disposer (${props.hotkeys.editLayout}) — déplacer, redimensionner et masquer les widgets de l'overlay.`}
        onClick={() => { props.onSetMode(mode() === "edit" ? "locked" : "edit"); }}
      />
    </div>
  );
}

function historySubtitle(count: number): string {
  if (count === 0) { return t("Tes parties, débriefs et statistiques"); }
  return count === 1 ? t("1 partie enregistrée sur ce PC") : `${String(count)} ${t("parties enregistrées sur ce PC")}`;
}

function gameSubtitle(store: ScioStore): string | null {
  const mode = store.snapshot().gameMode;
  if (mode === null) { return store.snapshot().lastEventNote; }
  const patch = store.patchStatus()?.patch ?? "";
  return formatModeLabel(mode) + (patch === "" ? "" : ` · patch ${patch}`);
}

function pageHeading(page: Page, store: ScioStore, matchCount: number): { readonly title: string; readonly subtitle: string | null } {
  if (page === "game") { return { title: formatPhaseLabel(store.snapshot().phase), subtitle: gameSubtitle(store) }; }
  if (page === "history") {
    return { title: t("Historique"), subtitle: historySubtitle(matchCount) };
  }
  const [title, subtitle] = PAGE_TITLES[page];
  if (page !== "champions") {
    return { title: t(title), subtitle: t(subtitle) };
  }
  const patch = store.patchStatus()?.patch.split(".").slice(0, 2).join(".") ?? "";
  const elo = formatEloLabel(store.config().eloBracket);
  return { title: t(title), subtitle: patch === "" ? elo : `${t("Patch")} ${patch} · ${elo}` };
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
    props.page === "game" && props.store.snapshot().champSelect !== null ? props.store.champSelectBundle() : null;
  return (
    <header class="flex h-14 shrink-0 items-center gap-[18px] border-b border-line pr-5 pl-7">
      <h1 class="scio-label shrink-0 text-[11px] text-base-content">{heading().title}</h1>
      <Show when={heading().subtitle}>{(subtitle) => <span class="min-w-0 truncate text-[13px] text-muted">{subtitle()}</span>}</Show>
      <div class="shrink-0">
        <Show when={props.page === "history"}>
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
