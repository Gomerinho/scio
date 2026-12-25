import { For, Show, type JSX } from "solid-js";

import { skillTitle } from "../shared/SkillOrder";
import type { SkillKey } from "../shared/types";

export function SkillPath(props: { readonly order: readonly SkillKey[]; readonly priority: readonly SkillKey[] }): JSX.Element {
  return (
    <Show when={props.order.length > 0}>
      <section>
        <h2 class="text-lg font-semibold">{skillTitle(props.priority)}</h2>
        <ol class="mt-2 grid gap-1 text-center" style={{ "grid-template-columns": `repeat(${String(props.order.length)}, minmax(0, 32px))` }}>
          <For each={props.order}>
            {(key, idx) => (
              <li>
                <span class="block text-xs text-muted">{idx() + 1}</span>
                <b class="block rounded-xs py-1 font-semibold" classList={{ "bg-base-content text-base-100": key === "R", "bg-panel": key !== "R" }}>{key}</b>
              </li>
            )}
          </For>
        </ol>
      </section>
    </Show>
  );
}
