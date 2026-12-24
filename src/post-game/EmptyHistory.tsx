import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Portrait, PortraitName } from "../shell/Portrait";

const STEPS: readonly (readonly [string, string])[] = [
  ["1 partie", "Le débrief : ta note, l'écart d'équipement et ce que tu peux corriger."],
  ["5 parties", "Avec un même champion : son premier pourcentage de victoires."],
  ["20 parties", "Avec un même champion : Scio te dit s'il te réussit vraiment."],
];

export function EmptyHistory(props: { readonly champion: string | null; readonly onOpenChampions: () => void }): JSX.Element {
  return (
    <div class="@container pt-12">
      <Show when={props.champion}>
        {(champion) => (
          <Portrait champion={champion()} dim>
            {() => (
              <>
                <PortraitName name={t("0 partie")} />
                <p class="mt-2 text-lg">{champion()} {t("est dans ton pool")}</p>
                <p class="mt-1 text-muted">{t("En couleur après ta première partie")}</p>
              </>
            )}
          </Portrait>
        )}
      </Show>
      <h2 class="text-title">{t("Joue une partie, cette page se remplit")}</h2>
      <p class="mt-2 max-w-[56ch] text-muted">{t("Scio enregistre chaque partie tout seul, tant qu'il est ouvert pendant que tu joues.")}</p>
      <button type="button" class="scio-cta mt-6" onClick={() => { props.onOpenChampions(); }}>{t("Choisir un champion")}</button>
      <ul class="mt-12 grid gap-x-12 gap-y-8 @xl:grid-cols-3">
        <For each={STEPS}>
          {([count, text]) => <li><p class="text-lg font-semibold">{t(count)}</p><p class="mt-2 text-muted">{t(text)}</p></li>}
        </For>
      </ul>
    </div>
  );
}
