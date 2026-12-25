import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";

export function EmptyChampions(props: { readonly onManagePool: () => void }): JSX.Element {
  return (
    <section class="pt-4">
      <h2 class="text-title">{t("Choisis un champion")}</h2>
      <button type="button" class="scio-cta mt-6" onClick={() => { props.onManagePool(); }}>{t("Configurer ton pool")}</button>
    </section>
  );
}

export function ExploreError(props: { readonly message: string; readonly opponent: string | null; readonly onClearOpponent: () => void }): JSX.Element {
  return (
    <section class="pt-4">
      <h2 class="text-title">{t("Ce champion ne s'est pas chargé")}</h2>
      <p role="alert" class="mt-2 text-error">{props.message}</p>
      <Show when={props.opponent}>
        {(name) => <button type="button" class="scio-btn mt-6" onClick={() => { props.onClearOpponent(); }}>{t("Retirer")} {name()}</button>}
      </Show>
    </section>
  );
}
