import { createEffect, createSignal, For, Show, type JSX } from "solid-js";

import { evaluateMayhemAugments, searchAugments } from "../shared/ipc";
import type {
  AugmentEntry,
  InGameState,
  MatchDecision,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
} from "../shared/types";
import {
  AramModifiersBar,
  AugmentSearchBox,
  OfferedAugmentCard,
  rarityLabel,
} from "./MayhemParts";

interface MayhemWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly onRerollAugments: () => void;
}

function replaceAugmentSlot(
  offered: readonly MayhemAugmentSnapshot[],
  slot: number,
  entry: AugmentEntry,
): readonly MayhemAugmentSnapshot[] {
  const list = [...offered];
  const replacement: MayhemAugmentSnapshot = {
    id: entry.apiName,
    name: entry.name,
    tier: rarityLabel(entry.rarity),
    summary: entry.description,
  };
  while (list.length <= slot) {
    list.push(replacement);
  }
  list[slot] = replacement;
  return list;
}

function MayhemStatusBanner(props: {
  readonly picked: readonly MayhemAugmentSnapshot[];
  readonly rerolls: number;
  readonly advice: MayhemPickAdvice | null;
  readonly onReroll: () => void;
}): JSX.Element {
  return (
    <>
      <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span class="text-base-content/75">
          Acquises :{" "}
          <strong>
            {props.picked.length === 0 ? "Aucune" : props.picked.map((a) => a.name).join(", ")}
          </strong>
        </span>
        <button
          type="button"
          class="btn btn-xs"
          classList={{
            "btn-warning": props.advice?.shouldReroll === true,
            "btn-accent": props.advice?.shouldReroll !== true,
          }}
          disabled={props.rerolls === 0}
          onClick={() => {
            props.onReroll();
          }}
        >
          Reroll ({props.rerolls})
        </button>
      </div>
      <Show when={props.advice}>
        {(adv) => (
          <div
            class="rounded px-2 py-1 text-xs font-medium border"
            classList={{
              "bg-warning/15 border-warning/50 text-warning": adv().shouldReroll,
              "bg-success/10 border-success/35 text-success": !adv().shouldReroll,
            }}
          >
            {adv().rerollReason}
          </div>
        )}
      </Show>
    </>
  );
}

function MayhemDecisionPanel(props: {
  readonly offered: readonly MayhemAugmentSnapshot[];
  readonly picked: readonly MayhemAugmentSnapshot[];
  readonly rerolls: number;
  readonly advice: MayhemPickAdvice | null;
  readonly activeSlot: number;
  readonly query: string;
  readonly searchResults: readonly AugmentEntry[];
  readonly onReroll: () => void;
  readonly onFocusSlot: (idx: number) => void;
  readonly onPickAugment: (aug: MayhemAugmentSnapshot) => void;
  readonly onQueryChange: (value: string) => void;
  readonly onAssignResult: (entry: AugmentEntry) => void;
}): JSX.Element {
  return (
    <div class="mt-2.5 space-y-2">
      <MayhemStatusBanner
        picked={props.picked}
        rerolls={props.rerolls}
        advice={props.advice}
        onReroll={props.onReroll}
      />
      <div class="grid gap-2 sm:grid-cols-3">
        <For each={props.offered}>
          {(aug, idx) => (
            <OfferedAugmentCard
              augment={aug}
              evaluation={props.advice?.evaluations[idx()]}
              activeSlot={props.activeSlot === idx()}
              isBest={
                props.advice !== null &&
                props.advice.bestIndex === idx() &&
                !props.advice.shouldReroll
              }
              onFocusSlot={() => {
                props.onFocusSlot(idx());
              }}
              onPick={() => {
                props.onPickAugment(aug);
              }}
            />
          )}
        </For>
      </div>
      <AugmentSearchBox
        activeSlot={props.activeSlot}
        query={props.query}
        results={props.searchResults}
        onQueryChange={props.onQueryChange}
        onSelectSlot={props.onFocusSlot}
        onPickResult={props.onAssignResult}
      />
    </div>
  );
}

function mayhemOfferedSignature(game: InGameState): string {
  const mayhem = game.mayhem;
  if (mayhem === null) {
    return "";
  }
  const ids = mayhem.offeredAugments.map((entry) => entry.id).join(",");
  return `${ids}#${String(mayhem.rerollsRemaining)}`;
}

interface MayhemController {
  readonly offered: () => readonly MayhemAugmentSnapshot[];
  readonly picked: () => readonly MayhemAugmentSnapshot[];
  readonly rerolls: () => number;
  readonly customAdvice: () => MayhemPickAdvice | null;
  readonly activeSlot: () => number;
  readonly onFocusSlot: (slot: number) => void;
  readonly query: () => string;
  readonly searchResults: () => readonly AugmentEntry[];
  readonly onQueryChange: (nextQuery: string) => void;
  readonly onPickAugment: (aug: MayhemAugmentSnapshot) => void;
  readonly onAssignResult: (entry: AugmentEntry) => void;
}

function createMayhemState(props: MayhemWidgetProps): MayhemController {
  const [customOffered, setCustomOffered] = createSignal<readonly MayhemAugmentSnapshot[] | null>(null);
  const [customPicked, setCustomPicked] = createSignal<readonly MayhemAugmentSnapshot[] | null>(null);
  const [customAdvice, setCustomAdvice] = createSignal<MayhemPickAdvice | null>(null);
  const [activeSlot, setActiveSlot] = createSignal(0);
  const [query, setQuery] = createSignal("");
  const [searchResults, setSearchResults] = createSignal<readonly AugmentEntry[]>([]);

  let lastSig = "";
  let lastChamp = "";
  let lastTime = 0;
  let searchSeq = 0;
  let evalSeq = 0;

  createEffect(() => {
    const reset = props.game.activeChampion !== lastChamp || props.game.gameTimeSec < lastTime;
    lastChamp = props.game.activeChampion;
    lastTime = props.game.gameTimeSec;
    const sig = mayhemOfferedSignature(props.game);
    if (sig.length === 0) {
      lastSig = "";
      evalSeq += 1;
      setCustomOffered(null);
      setCustomPicked(null);
      setCustomAdvice(null);
      return;
    }
    if (reset) {
      setCustomPicked(null);
    }
    if (reset || sig !== lastSig) {
      lastSig = sig;
      evalSeq += 1;
      setCustomOffered(null);
      setCustomAdvice(null);
    }
  });

  const offered = (): readonly MayhemAugmentSnapshot[] => customOffered() ?? props.game.mayhem?.offeredAugments ?? [];
  const picked = (): readonly MayhemAugmentSnapshot[] => customPicked() ?? props.game.mayhem?.pickedAugments ?? [];
  const rerolls = (): number => props.game.mayhem?.rerollsRemaining ?? 0;

  const reevaluate = (nextOffered: readonly MayhemAugmentSnapshot[], nextPicked: readonly MayhemAugmentSnapshot[]): void => {
    const seq = ++evalSeq;
    void evaluateMayhemAugments(nextOffered, nextPicked, rerolls()).then((res) => {
      if (seq === evalSeq && res !== null) {
        setCustomAdvice(res);
      }
    });
  };

  const onQueryChange = (nextQuery: string): void => {
    setQuery(nextQuery);
    const seq = ++searchSeq;
    if (nextQuery.trim().length === 0) {
      setSearchResults([]);
      return;
    }
    void searchAugments(nextQuery).then((res) => {
      if (seq === searchSeq) {
        setSearchResults(res);
      }
    });
  };

  const onPickAugment = (aug: MayhemAugmentSnapshot): void => {
    if (!picked().some((entry) => entry.id === aug.id)) {
      const nextPicked = [...picked(), aug];
      setCustomPicked(nextPicked);
      reevaluate(offered(), nextPicked);
    }
  };

  const onAssignResult = (entry: AugmentEntry): void => {
    const nextList = replaceAugmentSlot(offered(), activeSlot(), entry);
    setCustomOffered(nextList);
    setQuery("");
    setSearchResults([]);
    setActiveSlot((activeSlot() + 1) % 3);
    reevaluate(nextList, picked());
  };

  const onFocusSlot = (slot: number): void => {
    setActiveSlot(slot);
  };

  return { offered, picked, rerolls, customAdvice, activeSlot, onFocusSlot, query, searchResults, onQueryChange, onPickAugment, onAssignResult };
}

export function MayhemWidget(props: MayhemWidgetProps): JSX.Element {
  const s = createMayhemState(props);

  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
          ARAM {props.game.mayhem === null ? "" : "& Mayhem"}
        </span>
        <Show when={props.game.aramModifiers}>{(mods) => <AramModifiersBar mods={mods()} />}</Show>
      </div>
      <Show when={props.game.mayhem !== null}>
        <MayhemDecisionPanel
          offered={s.offered()}
          picked={s.picked()}
          rerolls={s.rerolls()}
          advice={s.customAdvice() ?? props.decision?.mayhemAdvice ?? null}
          activeSlot={s.activeSlot()}
          query={s.query()}
          searchResults={s.searchResults()}
          onReroll={props.onRerollAugments}
          onFocusSlot={s.onFocusSlot}
          onPickAugment={s.onPickAugment}
          onQueryChange={s.onQueryChange}
          onAssignResult={s.onAssignResult}
        />
      </Show>
    </section>
  );
}
