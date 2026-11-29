import { For, Index, Show, type JSX } from "solid-js";

import type { SkillKey } from "../shared/types";
import { PanelHeader } from "./Panel";

const KEYS: readonly SkillKey[] = ["Q", "W", "E", "R"];

export function SkillOrderPanel(props: {
  readonly order: readonly SkillKey[];
  readonly priority: readonly SkillKey[];
  readonly level: number;
}): JSX.Element {
  const columns = (): JSX.CSSProperties => ({
    "grid-template-columns": `1.25rem repeat(${String(props.order.length)}, minmax(0, 1fr))`,
  });

  return (
    <section class="scio-panel">
      <PanelHeader title="Compétences" aside={() => <span class="font-bold tracking-wider text-accent">{props.priority.join(" › ")}</span>} />
      <div class="grid gap-0.5 px-4 py-3 text-[10px] tabular-nums" style={columns()}>
        <span />
        <Index each={props.order}>
          {(_, idx) => (
            <span class="text-center" classList={{ "font-bold text-primary": idx + 1 === props.level, "text-muted": idx + 1 !== props.level }}>
              {idx + 1}
            </span>
          )}
        </Index>
        <For each={KEYS}>
          {(key) => (
            <>
              <span class="font-bold text-base-content/70">{key}</span>
              <Index each={props.order}>
                {(skill, idx) => (
                  <span
                    class="flex h-5 items-center justify-center rounded-[2px] font-bold"
                    classList={{
                      "bg-accent/80 text-accent-content": skill() === key && idx + 1 > props.level,
                      "bg-primary/25 text-primary": skill() === key && idx + 1 <= props.level,
                      "bg-base-content/5": skill() !== key,
                    }}
                  >
                    <Show when={skill() === key}>{key}</Show>
                  </span>
                )}
              </Index>
            </>
          )}
        </For>
      </div>
    </section>
  );
}
