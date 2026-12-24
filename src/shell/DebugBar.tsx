import { createSignal, For, type JSX } from "solid-js";

import type { ScioStore } from "../shared/store";
import type { AppPhase, MockScenarioId } from "../shared/types";

const SCENARIOS: readonly (readonly [MockScenarioId, string])[] = [
  ["idle", "Veille"],
  ["champSelectRanked", "1. Champ Select"],
  ["champSelectAram", "1b. Champ Select ARAM"],
  ["inGameRift", "2. Faille"],
  ["inGameAram", "3. ARAM"],
  ["inGameMayhem", "4. Mayhem"],
];

export function DebugBar(props: { readonly store: ScioStore; readonly phase: AppPhase }): JSX.Element {
  const [gold, setGold] = createSignal(1420);
  const isMock = (): boolean => props.store.snapshot().isMock;
  const active = (): MockScenarioId => props.store.snapshot().activeScenario;
  const disabled = (): boolean => !isMock() || props.phase !== "inGame";
  return (
    <footer class="bg-base-200 px-4 py-2">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1">
          <button type="button" class="btn btn-xs" classList={{ "btn-success": !isMock(), "btn-outline": isMock() }} onClick={() => void props.store.setDataSource("live")}>
            Live LoL
          </button>
          <span class="badge badge-warning badge-xs font-semibold">MOCK DEV</span>
          <For each={SCENARIOS}>
            {([id, label]) => (
              <button
                type="button"
                class="btn btn-xs"
                classList={{ "btn-primary": isMock() && active() === id, "btn-ghost": !isMock() || active() !== id }}
                onClick={() => void props.store.loadScenario(id)}
              >
                {label}
              </button>
            )}
          </For>
        </div>
        <div class="flex flex-wrap items-center gap-1">
          <button type="button" class="btn btn-xs btn-outline" disabled={disabled()} onClick={() => void props.store.advanceTime(30)}>+30s</button>
          <button type="button" class="btn btn-xs btn-outline" disabled={disabled()} onClick={() => void props.store.advanceTime(120)}>+2m</button>
          <input
            type="number"
            min="0"
            max="20000"
            step="100"
            value={gold()}
            class="input input-bordered input-xs w-20"
            disabled={disabled()}
            onInput={(event) => {
              const parsed = Math.trunc(Number(event.currentTarget.value));
              if (!Number.isNaN(parsed) && parsed >= 0) { setGold(parsed); }
            }}
          />
          <button type="button" class="btn btn-xs btn-accent" disabled={disabled()} onClick={() => void props.store.simulateBack(gold())}>Back</button>
          <button type="button" class="btn btn-xs btn-outline" disabled={disabled()} onClick={() => void props.store.toggleCombat()}>Combat</button>
        </div>
      </div>
    </footer>
  );
}
