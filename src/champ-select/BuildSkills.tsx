import { For, Show, type JSX } from "solid-js";

import { Icon } from "../shared/Icon";
import type { SkillKey } from "../shared/types";

const SKILL_ROWS: readonly SkillKey[] = ["Q", "W", "E", "R"];
const LEVELS: readonly number[] = Array.from({ length: 18 }, (_, idx) => idx + 1);

function PriorityChips(props: { readonly priority: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex items-center gap-1">
      <For each={props.priority}>
        {(key, idx) => (
          <>
            <Show when={idx() > 0}>
              <Icon name="chevronRight" size={12} class="text-muted" />
            </Show>
            <b
              class="grid size-[26px] place-items-center rounded-[7px] border text-[13px] font-bold"
              classList={{
                "border-transparent bg-base-content text-base-100": idx() === 0,
                "border-frame bg-base-300": idx() > 0,
              }}
            >
              {key}
            </b>
          </>
        )}
      </For>
    </div>
  );
}

function LevelGrid(props: { readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="grid gap-0.5" style={{ "grid-template-columns": "14px repeat(18, 15px)" }}>
      <For each={SKILL_ROWS}>
        {(row) => (
          <>
            <em class="grid h-3 place-items-center text-[10px] text-muted not-italic">{row}</em>
            <For each={LEVELS}>
              {(level) => (
                <i
                  class="grid h-3 place-items-center rounded-[3px] text-[8.5px] font-bold not-italic"
                  classList={{
                    "bg-base-300 text-transparent": props.order[level - 1] !== row,
                    "bg-base-content/90 text-base-100": props.order[level - 1] === row && row !== "R",
                    "bg-gold text-base-100": props.order[level - 1] === row && row === "R",
                  }}
                >
                  {level}
                </i>
              )}
            </For>
          </>
        )}
      </For>
    </div>
  );
}

export function SkillRow(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex items-center gap-4">
      <PriorityChips priority={props.priority} />
      <LevelGrid order={props.order} />
    </div>
  );
}
