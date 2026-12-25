import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";

export function ExploreError(props: {
  readonly champion: string;
  readonly message: string;
  readonly opponent: string | null;
  readonly onRetry: () => void;
  readonly onBack: () => void;
  readonly onClearOpponent: () => void;
}): JSX.Element {
  return (
    <section role="alert" class="rounded-sm bg-panel p-6">
      <h2 class="text-title">{t("Fiche indisponible :")} {props.champion}</h2>
      <p class="mt-2 text-muted">{props.message}</p>
      <div class="mt-6 flex flex-wrap gap-2">
        <button type="button" class="btn bg-signal text-signal-ink" onClick={() => { props.onRetry(); }}>{t("Réessayer")}</button>
        <Show when={props.opponent}>
          {(name) => <button type="button" class="btn bg-base-300 hover:brightness-125" onClick={() => { props.onClearOpponent(); }}>{t("Retirer")} {name()}</button>}
        </Show>
        <button type="button" class="btn bg-base-300 hover:brightness-125" onClick={() => { props.onBack(); }}>{t("Retour aux champions")}</button>
      </div>
    </section>
  );
}
