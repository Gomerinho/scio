import { For, Show, type JSX } from "solid-js";

import type { ModeLayout, OverlayConfig } from "../shared/types";
import { Icon } from "../shared/Icon";
import { t } from "../shared/i18n";
import { DEFAULT_MODE_LAYOUT } from "../shared/ipc";
import { Portrait, PortraitName } from "../shell/Portrait";

interface Step {
  readonly title: string;
  readonly text: string;
  readonly action: string;
  readonly done: string | null;
  readonly run: () => void;
}

function StepRow(props: { readonly index: number; readonly step: Step; readonly next: boolean }): JSX.Element {
  return (
    <li class="grid grid-cols-[32px_minmax(0,1fr)] gap-x-4">
      <span class="font-display text-title leading-none font-bold" classList={{ "text-muted": props.step.done !== null }}>
        <Show when={props.step.done === null} fallback={<Icon name="check" size={24} />}>{props.index + 1}</Show>
      </span>
      <div>
        <h2 class="text-lg font-semibold">{props.step.title}</h2>
        <Show
          when={props.step.done}
          fallback={
            <>
              <p class="mt-1 max-w-[56ch] text-muted">{props.step.text}</p>
              <button type="button" class={props.next ? "scio-cta mt-4" : "mt-2 font-semibold underline decoration-muted underline-offset-4 hover:decoration-base-content"} onClick={() => { props.step.run(); }}>
                {props.step.action}
              </button>
            </>
          }
        >
          {(done) => (
            <p class="mt-1 text-muted">
              {done()}.{" "}
              <button type="button" class="font-semibold underline underline-offset-4 hover:text-base-content" onClick={() => { props.step.run(); }}>{t("Changer")}</button>
            </p>
          )}
        </Show>
      </div>
    </li>
  );
}

function arranged(layout: ModeLayout): boolean {
  const moved = DEFAULT_MODE_LAYOUT.enabledWidgets.some((widget) => {
    const current = layout.widgets[widget];
    const base = DEFAULT_MODE_LAYOUT.widgets[widget];
    return current.x !== base.x || current.y !== base.y || current.width !== base.width;
  });
  return moved || layout.enabledWidgets.length !== DEFAULT_MODE_LAYOUT.enabledWidgets.length;
}

function overlayDone(overlay: OverlayConfig): string | null {
  return arranged(overlay) || arranged(overlay.aram) ? `${String(overlay.enabledWidgets.length)} ${t("widgets")}` : null;
}

export function SetupSteps(props: {
  readonly pool: readonly string[];
  readonly eloLabel: string;
  readonly overlay: OverlayConfig;
  readonly onOpenPool: () => void;
  readonly onOpenSettings: () => void;
  readonly onOpenOverlay: () => void;
}): JSX.Element {
  const steps = (): readonly Step[] => [
    {
      title: t("Ton Champion Pool"),
      text: t("Choisis 1 à 3 champions par rôle, ou importe-les depuis ton historique LoL."),
      action: t("Configurer mon pool"),
      done: props.pool.length > 0 ? `${String(props.pool.length)} ${t("champions")}` : null,
      run: props.onOpenPool,
    },
    {
      title: t("Ta tranche Elo"),
      text: t("Les builds et la comparaison de tes parties suivent ta tranche."),
      action: t("Choisir"),
      done: props.eloLabel,
      run: props.onOpenSettings,
    },
    {
      title: t("Ton overlay"),
      text: t("Place les widgets sur ton écran de jeu avant ta première partie."),
      action: t("Disposer l'overlay"),
      done: overlayDone(props.overlay),
      run: props.onOpenOverlay,
    },
  ];
  const nextIndex = (): number => steps().findIndex((step) => step.done === null);
  return (
    <section>
      <Show when={props.pool[0]}>
        {(champion) => (
          <Portrait champion={champion()} dim>
            {() => <><PortraitName name={champion()} /><p class="mt-2 text-lg">{t("Premier de ton pool")}</p><p class="mt-1 text-muted">{t("En couleur après ta première partie")}</p></>}
          </Portrait>
        )}
      </Show>
      <h1 class="text-title">{t("Prépare Scio en 3 étapes")}</h1>
      <p class="mt-2 max-w-[56ch] text-muted">
        {t("Ensuite, lance une file : ton matchup, tes runes et ton build apparaîtront ici dès la sélection.")}
      </p>
      <ol class="mt-8 space-y-8">
        <For each={steps()}>{(step, index) => <StepRow index={index()} step={step} next={index() === nextIndex()} />}</For>
      </ol>
    </section>
  );
}
