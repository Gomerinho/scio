import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { AramBalanceModifiers } from "../shared/types";

type Tone = "good" | "bad" | "neutral";

function tone(multiplier: number, lowerIsBetter = false): Tone {
  const delta = Math.round((multiplier - 1) * 100);
  if (delta === 0) {
    return "neutral";
  }
  return (delta > 0) === lowerIsBetter ? "bad" : "good";
}

function modifierStats(mods: AramBalanceModifiers): readonly (readonly [string, string, Tone])[] {
  return [
    ["Infligés", formatModifierPercent(mods.dmgDealt), tone(mods.dmgDealt)],
    ["Subis", formatModifierPercent(mods.dmgTaken), tone(mods.dmgTaken, true)],
    ["Soins", formatModifierPercent(mods.healing), tone(mods.healing)],
    ["Boucliers", formatModifierPercent(mods.shielding), tone(mods.shielding)],
    ["Hâte", String(mods.abilityHaste), "neutral"],
    ["Hâte invoc.", `+${String(mods.summonerHaste)}`, "neutral"],
  ];
}

export function AramModifiers(props: { readonly modifiers: AramBalanceModifiers | null }): JSX.Element {
  return (
    <Show when={props.modifiers}>
      {(mods) => (
        <div class="relative z-10 col-start-3 flex min-w-0 flex-col items-end gap-1.5">
          <span class="scio-label">{t("Équilibrage ARAM")}</span>
          <dl class="grid grid-cols-3 gap-x-4 gap-y-1.5 text-right">
            <For each={modifierStats(mods())}>
              {([label, value, valueTone]) => (
                <div class="min-w-0">
                  <dt class="truncate text-[11px] text-muted">{t(label)}</dt>
                  <dd
                    class="text-sm font-bold tabular-nums"
                    classList={{
                      "text-success": valueTone === "good",
                      "text-error": valueTone === "bad",
                      "text-base-content/70": valueTone === "neutral",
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
