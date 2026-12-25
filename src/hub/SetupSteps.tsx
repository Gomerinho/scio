import { lazy, Show, Suspense, type JSX } from "solid-js";

import { formatEloLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { DEFAULT_CONFIG, DEFAULT_MODE_LAYOUT } from "../shared/ipc";
import type { Memory } from "../shared/memory";
import { SegmentedControl, type Segment } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { EloBracket, ModeLayout, OverlayConfig } from "../shared/types";
import type { HubNavigation } from "./HubView";
import { PoolStep } from "./PoolStep";

const OverlayPreview = lazy(() => import("./OverlayPreview").then((m) => ({ default: m.OverlayPreview })));

const ELO_BRACKETS: readonly EloBracket[] = ["emeraldPlus", "gold", "allRanks"];
const eloSegments = (): readonly Segment<EloBracket>[] => ELO_BRACKETS.map((id) => ({ id, label: formatEloLabel(id) }));

function SetupRow(props: {
  readonly index: number | null;
  readonly title: string;
  readonly benefit: string;
  readonly state: string;
  readonly todo?: boolean;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <li class="flex gap-4 p-4">
      <Show when={props.index}>
        {(index) => <span class="w-6 shrink-0 font-display text-title leading-none font-bold" classList={{ "text-muted": props.todo !== true }}>{index()}</span>}
      </Show>
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline justify-between gap-4">
          <h2 class="text-lg font-semibold">{props.title}</h2>
          <span class="shrink-0 text-xs" classList={{ "text-muted": props.todo !== true, "font-semibold": props.todo === true }}>{props.state}</span>
        </div>
        <p class="mt-1 mb-3 text-muted">{props.benefit}</p>
        {props.children()}
      </div>
    </li>
  );
}

function moved(layout: ModeLayout): boolean {
  return DEFAULT_MODE_LAYOUT.enabledWidgets.some((widget) => {
    const current = layout.widgets[widget];
    const base = DEFAULT_MODE_LAYOUT.widgets[widget];
    return !layout.enabledWidgets.includes(widget) || current.x !== base.x || current.y !== base.y || current.width !== base.width;
  });
}

const customized = (overlay: OverlayConfig): boolean => moved(overlay) || moved(overlay.aram);

export function PresetRows(props: { readonly store: ScioStore; readonly numbered: boolean; readonly onOpenOverlay: () => void }): JSX.Element {
  const elo = (): EloBracket => props.store.config().eloBracket;
  return (
    <>
      <SetupRow
        index={props.numbered ? 2 : null} title={t("Ta tranche Elo")} benefit={t("Builds et stats viennent de ce niveau.")}
        state={elo() === DEFAULT_CONFIG.eloBracket ? t("Par défaut") : t("Personnalisé")}
      >
        {() => (
          <SegmentedControl
            ariaLabel={t("Tranche Elo")} segments={eloSegments()} value={elo()}
            onChange={(eloBracket) => { void props.store.updateConfig({ ...props.store.config(), eloBracket }); }}
          />
        )}
      </SetupRow>
      <SetupRow
        index={props.numbered ? 3 : null} title={t("Ton overlay")} benefit={t("Place chaque widget où il ne gêne pas.")}
        state={customized(props.store.config().overlay) ? t("Personnalisé") : t("Par défaut")}
      >
        {() => (
          <button type="button" class="btn h-9 bg-base-300 hover:brightness-125" onClick={() => { props.onOpenOverlay(); }}>{t("Disposer l'overlay")}</button>
        )}
      </SetupRow>
    </>
  );
}

export function SetupSteps(props: { readonly store: ScioStore; readonly memory: Memory; readonly nav: HubNavigation }): JSX.Element {
  return (
    <section>
      <h1 class="text-title text-balance">{t("Choisis ton pool, le reste est déjà réglé")}</h1>
      <div class="mt-6 grid items-start gap-6 @3xl:grid-cols-2">
        <ol class="scio-panel divide-y divide-line">
          <SetupRow index={1} title={t("Ton Champion Pool")} benefit={t("Tes builds et ta draft partent de là.")} state={t("À faire")} todo>
            {() => (
              <PoolStep
                connected={props.store.snapshot().phase === "client"}
                onImport={props.memory.importHistory}
                onSave={(championPool) => { void props.store.updateConfig({ ...props.store.config(), championPool }); }}
                onOpenPool={props.nav.onOpenPool}
              />
            )}
          </SetupRow>
          <PresetRows store={props.store} numbered onOpenOverlay={props.nav.onOpenOverlay} />
        </ol>
        <section class="scio-panel p-4">
          <h2 class="text-lg font-semibold">{t("Ce que tu verras en jeu")}</h2>
          <p class="mt-1 mb-3 text-muted">{t("Une partie d'exemple avec ta disposition.")}</p>
          <Suspense fallback={<div class="aspect-video rounded-sm bg-base-300" />}>
            <OverlayPreview store={props.store} onOpen={props.nav.onOpenOverlay} />
          </Suspense>
        </section>
      </div>
    </section>
  );
}
