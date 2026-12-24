import { For, Index, Show, type JSX } from "solid-js";

import { t } from "./i18n";
import type { SkillKey } from "./types";

const SKILL_KEYS: readonly SkillKey[] = ["Q", "W", "E", "R"];
const MAX_LEVEL = 18;

function skillTitle(priority: readonly SkillKey[]): string {
  const [first, ...rest] = priority;
  return first === undefined ? t("Ordre des sorts") : [`${t("Monte")} ${first}`, ...rest].join(`, ${t("puis")} `);
}

export function SkillOrderGrid(props: { readonly order: readonly SkillKey[]; readonly priority: readonly SkillKey[] }): JSX.Element {
  return (
    <Show when={props.order.length > 0}>
      <section>
        <h2 class="text-lg font-semibold">{skillTitle(props.priority)}</h2>
        <p class="mt-1 text-muted">{t("Le point à prendre à chaque niveau, de 1 à 18.")}</p>
        <div class="mt-4 grid grid-cols-[24px_repeat(18,minmax(0,1fr))] gap-1">
          <For each={SKILL_KEYS}>
            {(key) => (
              <>
                <b class="font-semibold">{key}</b>
                <Index each={Array.from({ length: MAX_LEVEL }, (_, level) => props.order[level] === key)}>
                  {(on, level) => (
                    <i class="h-6 rounded-xs text-center text-xs leading-6 font-semibold not-italic" classList={{ "bg-base-content text-base-100": on(), "bg-panel text-transparent": !on() }}>
                      {level + 1}
                    </i>
                  )}
                </Index>
              </>
            )}
          </For>
        </div>
      </section>
    </Show>
  );
}
