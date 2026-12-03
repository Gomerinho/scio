import { For, Index, Show, type JSX } from "solid-js";

import type { SkillRanks } from "../shared/tempo-types";
import type { SkillStep } from "../shared/decision-types";
import type { SkillKey } from "../shared/types";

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

export function SkillsBlock(props: {
  readonly ranks: SkillRanks | null;
  readonly order: readonly SkillKey[];
  readonly level: number;
  readonly upcoming: readonly SkillStep[];
}): JSX.Element {
  const ranks = (): SkillRanks => props.ranks ?? ranksFromOrder(props.order, props.level);

  return (
    <div>
      <For each={KEYS}>
        {(key) => (
          <div class="grid grid-cols-[16px_minmax(0,1fr)] items-center gap-2.5 py-[5px]">
            <span class="text-center font-display text-[13px] font-bold text-base-content/70">{key}</span>
            <div class="flex gap-1">
              <Index each={Array.from({ length: PIPS })}>
                {(_, idx) => (
                  <i
                    class="h-1.5 flex-1 rounded-[2px]"
                    classList={{
                      invisible: key === "R" && idx >= ULT_PIPS,
                      "bg-base-content": idx < rankOf(ranks(), key),
                      "bg-base-300": idx >= rankOf(ranks(), key),
                    }}
                  />
                )}
              </Index>
            </div>
          </div>
        )}
      </For>
      <Show when={props.upcoming.length > 0}>
        <div class="mt-2.5 grid grid-cols-7 gap-1">
          <Index each={props.upcoming}>
            {(step, idx) => (
              <div
                class="flex flex-col items-center gap-1 rounded-lg border py-[7px]"
                classList={{
                  "border-base-content bg-base-content text-base-100": idx === 0,
                  "border-line bg-panel": idx > 0,
                }}
              >
                <small class="text-[10px] tabular-nums" classList={{ "text-base-100/60": idx === 0, "text-muted": idx > 0 }}>
                  {step().level}
                </small>
                <b class="font-display text-[15px] font-bold" classList={{ "text-gold": step().key === "R" && idx > 0 }}>{step().key}</b>
              </div>
            )}
          </Index>
        </div>
      </Show>
    </div>
  );
}
