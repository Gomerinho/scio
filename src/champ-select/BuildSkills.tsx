import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { SkillKey } from "../shared/types";

const OPENING_LEVELS = 3;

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

function FirstLevels(props: { readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex items-center gap-1.5" title={props.order.join(" ")}>
      <span class="text-[11px] text-muted">{t("Niv. 1–3")}</span>
      <For each={props.order.slice(0, OPENING_LEVELS)}>
        {(key) => <b class="grid size-[22px] place-items-center rounded-[6px] border border-line bg-base-200 text-xs font-bold">{key}</b>}
      </For>
    </div>
  );
}

export function SkillRow(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-x-5 gap-y-2">
      <PriorityChips priority={props.priority} />
      <Show when={props.order.length > 0}>
        <FirstLevels order={props.order} />
      </Show>
    </div>
  );
}
