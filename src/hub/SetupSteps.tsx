import { For, Show, type JSX } from "solid-js";

import { Icon } from "../shared/Icon";
import { t } from "../shared/i18n";

interface Step {
  readonly title: string;
  readonly text: string;
  readonly action: string;
  readonly done: string | null;
  readonly run: () => void;
}

function StepCard(props: { readonly index: number; readonly step: Step; readonly signal: boolean }): JSX.Element {
  return (
    <div class="flex items-start gap-3 rounded-xl border border-line px-4 py-3.5" classList={{ "bg-panel": props.step.done === null }}>
      <span class="flex size-[26px] shrink-0 items-center justify-center rounded-full border border-frame font-display text-[12px] font-bold">
        <Show when={props.step.done === null} fallback={<Icon name="check" size={13} />}>
          {props.index + 1}
        </Show>
      </span>
      <div class="min-w-0 flex-1">
        <b class="text-[13.5px]">{props.step.title}</b>
        <p class="mt-0.5 text-[12.5px] leading-[1.45] text-base-content/70">{props.step.text}</p>
        <div class="mt-2.5">
          <Show
            when={props.step.done}
            fallback={
              <button
                type="button"
                class={props.signal
                  ? "inline-flex h-8 items-center rounded-lg bg-signal px-3.5 text-[12.5px] font-bold text-signal-ink hover:brightness-110"
                  : "btn btn-sm btn-neutral border-frame text-base-content"}
                onClick={() => { props.step.run(); }}
              >
                {props.step.action}
              </button>
            }
          >
            {(done) => (
              <button type="button" class="inline-flex items-center gap-1 text-[12px] text-muted hover:text-base-content" onClick={() => { props.step.run(); }}>
                {t("Choisi")} : <b class="text-base-content">{done()}</b> · {t("changer")}
                <Icon name="chevronRight" size={12} />
              </button>
            )}
          </Show>
        </div>
      </div>
    </div>
  );
}

export function SetupSteps(props: {
  readonly poolSize: number;
  readonly eloLabel: string;
  readonly onOpenPool: () => void;
  readonly onOpenSettings: () => void;
  readonly onOpenOverlay: () => void;
}): JSX.Element {
  const steps = (): readonly Step[] => [
    {
      title: t("Ton Champion Pool"),
      text: t("Choisis 1 à 3 champions par rôle, ou importe-les depuis ton historique LoL."),
      action: t("Configurer mon pool"),
      done: props.poolSize > 0 ? `${String(props.poolSize)} ${t("champions")}` : null,
      run: props.onOpenPool,
    },
    {
      title: t("Ta tranche Elo"),
      text: t("Les builds et la comparaison de tes emblèmes suivent ta tranche."),
      action: t("Choisir"),
      done: props.eloLabel,
      run: props.onOpenSettings,
    },
    {
      title: t("Ton overlay"),
      text: t("Place les widgets sur ton écran de jeu avant ta première partie."),
      action: t("Disposer l'overlay"),
      done: null,
      run: props.onOpenOverlay,
    },
  ];
  const signalIndex = (): number => steps().findIndex((step) => step.done === null);
  return (
    <section class="min-w-0">
      <h2 class="font-display text-[22px] leading-tight font-bold">{t("Prépare Scio en 3 étapes")}</h2>
      <p class="mt-1.5 mb-4 text-[13px] text-base-content/70">
        {t("Ensuite, lance une file : ton matchup, tes runes et ton build apparaîtront ici dès la sélection.")}
      </p>
      <div class="grid gap-2.5">
        <For each={steps()}>{(step, index) => <StepCard index={index()} step={step} signal={index() === signalIndex()} />}</For>
      </div>
    </section>
  );
}
