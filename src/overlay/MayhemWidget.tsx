import { createEffect, createSignal, For, Show, type JSX } from "solid-js";

import { evaluateMayhemAugments, searchAugments } from "../shared/ipc";
import type {
  AiProvider,
  AugmentAdvice,
  AugmentEntry,
  InGameState,
  MatchDecision,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
} from "../shared/types";
import { createMayhemAiController } from "./mayhem-ai";
import {
  AramModifiersBar,
  AugmentSearchBox,
  OfferedAugmentCard,
  rarityLabel,
} from "./MayhemParts";

interface MayhemWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly aiProvider: AiProvider;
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
  readonly aiAdvice: AugmentAdvice | null;
  readonly aiProvider: AiProvider;
  readonly aiLoading: boolean;
  readonly onRequestAi: () => void;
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
        <div class="flex items-center gap-1.5">
          <Show when={props.aiProvider !== "off"}>
            <button
              type="button"
              class="btn btn-xs btn-outline btn-secondary"
              disabled={props.aiLoading}
              onClick={() => {
                props.onRequestAi();
              }}
            >
              {props.aiLoading ? "IA…" : "Avis IA"}
            </button>
          </Show>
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
      </div>
      <Show when={props.advice}>
        {(adv) => (
          <div
            class="flex flex-wrap items-center justify-between gap-1.5 rounded px-2 py-1 text-xs font-medium border"
            classList={{
              "bg-warning/15 border-warning/50 text-warning": adv().shouldReroll,
              "bg-success/10 border-success/35 text-success": !adv().shouldReroll,
            }}
          >
            <span>{adv().rerollReason}</span>
            <Show when={props.aiAdvice}>
              {(ai) => (
                <span class="badge badge-secondary badge-xs tabular-nums">
                  {ai().source === "mock" ? "IA Mock" : "IA"}{" "}
                  {Math.round(ai().confidence * 100)}% • {ai().microReason}
                </span>
              )}
            </Show>
          </div>
        )}
      </Show>
    </>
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

  return { offered, picked, rerolls, customAdvice, activeSlot, onFocusSlot: (slot) => { setActiveSlot(slot); }, query, searchResults, onQueryChange, onPickAugment, onAssignResult };
}

export function MayhemWidget(props: MayhemWidgetProps): JSX.Element {
  const s = createMayhemState(props);
  const ai = createMayhemAiController({
    provider: () => props.aiProvider,
    offered: s.offered,
    picked: s.picked,
    rerolls: s.rerolls,
  });
  const activeAdvice = (): MayhemPickAdvice | null => s.customAdvice() ?? props.decision?.mayhemAdvice ?? null;

  return (
    <section class="scio-surface rounded-box p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
          ARAM {props.game.mayhem === null ? "" : "& Mayhem"}
        </span>
        <Show when={props.game.aramModifiers}>{(mods) => <AramModifiersBar mods={mods()} />}</Show>
      </div>
      <Show when={props.game.mayhem !== null}>
        <div class="mt-2.5 space-y-2">
          <MayhemStatusBanner
            picked={s.picked()}
            rerolls={s.rerolls()}
            advice={activeAdvice()}
            aiAdvice={ai.advice()}
            aiProvider={props.aiProvider}
            aiLoading={ai.loading()}
            onRequestAi={ai.requestManual}
            onReroll={props.onRerollAugments}
          />
          <div class="grid gap-2 sm:grid-cols-3">
            <For each={s.offered()}>
              {(aug, idx) => (
                <OfferedAugmentCard
                  augment={aug}
                  evaluation={activeAdvice()?.evaluations[idx()]}
                  aiScore={ai.advice()?.scores[idx()]}
                  isAiPick={ai.advice()?.recommendedIndex === idx()}
                  activeSlot={s.activeSlot() === idx()}
                  isBest={activeAdvice()?.bestIndex === idx() && activeAdvice()?.shouldReroll === false}
                  onFocusSlot={() => { s.onFocusSlot(idx()); }}
                  onPick={() => { s.onPickAugment(aug); }}
                />
              )}
            </For>
          </div>
          <AugmentSearchBox
            activeSlot={s.activeSlot()}
            query={s.query()}
            results={s.searchResults()}
            onQueryChange={s.onQueryChange}
            onSelectSlot={s.onFocusSlot}
            onPickResult={s.onAssignResult}
          />
        </div>
      </Show>
    </section>
  );
}
