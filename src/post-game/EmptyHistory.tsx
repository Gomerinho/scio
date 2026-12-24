import { Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Portrait, PortraitName } from "../shell/Portrait";

export function EmptyHistory(props: { readonly champion: string | null; readonly onOpenChampions: () => void }): JSX.Element {
  return (
    <div class="pt-4">
      <Show when={props.champion}>
        {(champion) => (
          <Portrait champion={champion()} dim>
            {() => (
              <>
                <PortraitName name={champion()} />
                <p class="mt-2 text-lg">{t("Premier de ton pool")}</p>
              </>
            )}
          </Portrait>
        )}
      </Show>
      <h2 class="text-title">{t("Aucune partie enregistrée")}</h2>
      <p class="mt-2 max-w-[56ch] text-muted">{t("Garde Scio ouvert pendant que tu joues, il enregistre tes parties.")}</p>
      <button type="button" class="scio-cta mt-6" onClick={() => { props.onOpenChampions(); }}>{t("Choisir un champion")}</button>
    </div>
  );
}
