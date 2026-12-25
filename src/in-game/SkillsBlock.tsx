import { Index, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { SkillKey, SkillStep } from "../shared/types";

function skillTitle(ready: SkillKey | null, next: SkillStep | undefined): string | null {
  if (ready !== null) { return t("Monte {skill} maintenant").replace("{skill}", ready); }
  return next === undefined ? null : t("Monte {skill} au niveau {level}").replace("{skill}", next.key).replace("{level}", String(next.level));
}

export function SkillsBlock(props: { readonly ready: SkillKey | null; readonly upcoming: readonly SkillStep[] }): JSX.Element {
  return (
    <Show when={skillTitle(props.ready, props.upcoming[0])}>
      {(title) => (
        <section class="flex items-center justify-between gap-4">
          <h2 class="text-lg leading-6 font-semibold">{title()}</h2>
          <ol class="flex shrink-0 gap-1" aria-label={t("Prochains points de compétence")}>
            <Index each={props.upcoming.slice(0, 6)}>
              {(step, idx) => (
                <li class="w-8 rounded-xs py-1 text-center leading-4" classList={{ "bg-base-content text-base-100": idx === 0, "bg-panel": idx > 0 }}>
                  <span class="block text-xs leading-3 tabular-nums" classList={{ "text-muted": idx > 0 }}>{step().level}</span>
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
