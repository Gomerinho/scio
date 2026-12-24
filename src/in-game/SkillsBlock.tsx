import { For, Index, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import type { SkillKey, SkillRanks, SkillStep } from "../shared/types";

const KEYS: readonly SkillKey[] = ["Q", "W", "E", "R"];
const PIPS = 5;
const ULT_PIPS = 3;

function ranksFromOrder(order: readonly SkillKey[], level: number): SkillRanks {
  const taken = order.slice(0, level);
  const count = (key: SkillKey): number => taken.filter((skill) => skill === key).length;
  return { q: count("Q"), w: count("W"), e: count("E"), r: count("R") };
}

function rankOf(ranks: SkillRanks, key: SkillKey): number {
  const byKey: Readonly<Record<SkillKey, number>> = { Q: ranks.q, W: ranks.w, E: ranks.e, R: ranks.r };
  return byKey[key];
}

export function SkillsBlock(props: { readonly ranks: SkillRanks | null; readonly order: readonly SkillKey[]; readonly level: number; readonly upcoming: readonly SkillStep[] }): JSX.Element {
  const ranks = (): SkillRanks => props.ranks ?? ranksFromOrder(props.order, props.level);
  const title = (): string => {
    const next = props.upcoming[0];
    return next === undefined ? t("Compétences") : `${t("Prends")} ${next.key} ${t("au niveau")} ${String(next.level)}`;
  };
  return (
    <section>
      <h2 class="text-lg font-semibold">{title()}</h2>
      <div class="mt-4 space-y-3">
        <For each={KEYS}>
          {(key) => (
            <div class="grid grid-cols-[16px_minmax(0,1fr)] items-center gap-3">
              <b class="font-semibold">{key}</b>
              <div class="flex gap-1">
                <Index each={Array.from({ length: PIPS })}>
                  {(_, idx) => <i class="h-2 flex-1 rounded-xs" classList={{ invisible: key === "R" && idx >= ULT_PIPS, "bg-base-content": idx < rankOf(ranks(), key), "bg-base-300": idx >= rankOf(ranks(), key) }} />}
                </Index>
              </div>
            </div>
          )}
        </For>
      </div>
      <Show when={props.upcoming.length > 0}>
        <ol class="mt-6 flex gap-1" aria-label={t("Prochains points de compétence")}>
          <Index each={props.upcoming}>
            {(step, idx) => (
              <li class="flex-1 rounded-xs py-2 text-center" classList={{ "bg-base-content text-base-100": idx === 0, "bg-panel": idx > 0 }}>
                <span class="block text-xs" classList={{ "text-muted": idx > 0 }}>{step().level}</span>
                <b class="font-semibold">{step().key}</b>
              </li>
            )}
          </Index>
        </ol>
      </Show>
    </section>
  );
}
