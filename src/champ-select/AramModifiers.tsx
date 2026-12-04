import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { AramBalanceModifiers } from "../shared/types";

type Tone = "good" | "bad" | "none";

function tone(multiplier: number, lowerIsBetter = false): Tone {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "none";
  }
  return (delta > 0) === lowerIsBetter ? "bad" : "good";
}

function hasteTone(haste: number): Tone {
  if (haste === 0) {
    return "none";
  }
  return haste > 0 ? "good" : "bad";
}

function modifierStats(mods: AramBalanceModifiers): readonly (readonly [string, string, Tone])[] {
  return [
    ["Infligés", formatModifierPercent(mods.dmgDealt), tone(mods.dmgDealt)],
    ["Subis", formatModifierPercent(mods.dmgTaken), tone(mods.dmgTaken, true)],
    ["Soins", formatModifierPercent(mods.healing), tone(mods.healing)],
    ["Boucliers", formatModifierPercent(mods.shielding), tone(mods.shielding)],
    ["Hâte", String(mods.abilityHaste), hasteTone(mods.abilityHaste)],
    ["Hâte invoc.", `+${String(mods.summonerHaste)}`, hasteTone(mods.summonerHaste)],
  ];
}

export function AramModifiers(props: { readonly modifiers: AramBalanceModifiers | null; readonly compact?: boolean }): JSX.Element {
  return (
    <Show when={props.modifiers}>
      {(mods) => (
        <div class="relative z-10 col-start-3 flex min-w-0 flex-col items-end gap-1.5">
          <span class="scio-label" classList={{ "text-base-content/70! max-[999px]:hidden": props.compact === true }}>{t("Équilibrage ARAM")}</span>
          <dl
            class="grid grid-cols-3 text-right"
            classList={{ "gap-x-4 gap-y-1.5": props.compact !== true, "gap-x-3 min-[1000px]:grid-cols-6 min-[1000px]:gap-x-4 min-[1000px]:gap-y-0.5": props.compact === true }}
            aria-label={t("Équilibrage ARAM")}
          >
            <For each={modifierStats(mods())}>
              {([label, value, valueTone]) => (
                <div class="min-w-0">
                  <dt class="truncate text-[11px]" classList={{ "text-muted": props.compact !== true, "text-base-content/70 max-[999px]:leading-tight": props.compact === true }}>{t(label)}</dt>
                  <dd
                    class="text-sm font-bold tabular-nums"
                    classList={{
                      "max-[999px]:text-[12.5px] max-[999px]:leading-tight": props.compact === true,
                      "text-success": valueTone === "good",
                      "text-error": valueTone === "bad",
                      "text-muted": valueTone === "none",
                    }}
                  >
                    {value}
                  </dd>
                </div>
              )}
            </For>
          </dl>
        </div>
      )}
    </Show>
  );
}
