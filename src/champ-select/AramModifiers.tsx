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

export function AramModifiers(props: { readonly modifiers: AramBalanceModifiers | null }): JSX.Element {
  return (
    <Show when={props.modifiers}>
      {(mods) => (
        <dl class="mt-4 grid grid-cols-3 gap-x-3 gap-y-2" aria-label={t("Équilibrage ARAM")}>
          <For each={modifierStats(mods())}>
            {([label, value, valueTone]) => (
              <div class="min-w-0">
                <dt class="truncate text-xs text-muted">{t(label)}</dt>
                <dd class="font-semibold" classList={{ "text-info": valueTone === "good", "text-error": valueTone === "bad", "text-muted": valueTone === "none" }}>{value}</dd>
              </div>
            )}
          </For>
        </dl>
      )}
    </Show>
  );
}
