import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Skeleton } from "../shared/Skeleton";
import { Portrait } from "../shell/Portrait";

export function HubLoading(props: { readonly reservePortrait: boolean }): JSX.Element {
  return (
    <>
      <Show when={props.reservePortrait}><Portrait champion={null}>{() => null}</Portrait></Show>
      <Skeleton />
    </>
  );
}

export function HubFailed(props: { readonly onRetry: () => void }): JSX.Element {
  return (
    <section>
      <h1 class="text-title">{t("Ta dernière partie ne s'est pas chargée")}</h1>
      <button type="button" class="scio-cta mt-4" onClick={() => { props.onRetry(); }}>{t("Réessayer")}</button>
    </section>
  );
}
