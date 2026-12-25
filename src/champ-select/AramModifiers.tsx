import { For, Show, type JSX } from "solid-js";

import { formatModifierPercent } from "../shared/format";
import { t } from "../shared/i18n";
import type { AramBalanceModifiers } from "../shared/types";

export interface Modifier { readonly label: string; readonly value: string; readonly good: boolean }

const COMMON_SUMMONER_HASTE = 70;

function ratio(label: string, multiplier: number, lowerIsBetter = false): Modifier | null {
  const delta = Math.round((multiplier - 1) * 100);
  return delta === 0 ? null : { label, value: formatModifierPercent(multiplier), good: (delta > 0) !== lowerIsBetter };
}

function haste(label: string, gap: number): Modifier | null {
  return gap === 0 ? null : { label, value: `${gap > 0 ? "+" : "−"}${String(Math.abs(gap))}`, good: gap > 0 };
}

export function activeModifiers(mods: AramBalanceModifiers): readonly Modifier[] {
  return [
    ratio("Infligés", mods.dmgDealt),
    ratio("Subis", mods.dmgTaken, true),
    ratio("Soins", mods.healing),
    ratio("Boucliers", mods.shielding),
    ratio("Ténacité", mods.tenacity),
    ratio("Vitesse d'attaque", mods.attackSpeed),
    haste("Hâte", mods.abilityHaste),
    haste("Hâte invoc.", mods.summonerHaste - COMMON_SUMMONER_HASTE),
  ].filter((entry) => entry !== null);
}

export const modifierTone = (modifier: Modifier): string => (modifier.good ? "text-info" : "text-error");

export function AramModifiers(props: { readonly modifiers: AramBalanceModifiers | null; readonly class: string }): JSX.Element {
  return (
    <Show when={props.modifiers}>
      {(mods) => (
        <dl class={`flex flex-wrap gap-x-6 gap-y-1 ${props.class}`} aria-label={t("Équilibrage ARAM")}>
          <For each={activeModifiers(mods())}>
            {(modifier) => (
              <div class="flex gap-1 whitespace-nowrap">
                <dt class="text-muted">{t(modifier.label)}</dt>
                <dd class={`font-semibold ${modifierTone(modifier)}`}>{modifier.value}</dd>
              </div>
            )}
          </For>
        </dl>
      )}
    </Show>
  );
}
