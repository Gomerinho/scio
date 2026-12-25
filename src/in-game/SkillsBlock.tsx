import { Index, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { SkillStep } from "../shared/types";

export function SkillsBlock(props: { readonly upcoming: readonly SkillStep[] }): JSX.Element {
  return (
    <Show when={props.upcoming[0]}>
      {(next) => (
        <section>
          <h2 class="text-lg font-semibold">{t("Prends")} {next().key} {t("au niveau")} {next().level}</h2>
          <ol class="mt-4 flex gap-1" aria-label={t("Prochains points de compétence")}>
            <Index each={props.upcoming}>
              {(step, idx) => (
                <li class="flex-1 rounded-xs py-2 text-center" classList={{ "bg-base-content text-base-100": idx === 0, "bg-panel": idx > 0 }}>
                  <span class="block text-xs" classList={{ "text-muted": idx > 0 }}>{step().level}</span>
                  <b class="font-semibold">{step().key}</b>
                </li>
              )}
            </Index>
          </ol>
        </section>
      )}
    </Show>
  );
}
