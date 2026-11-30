import { createEffect, createSignal, For, Show, type JSX } from "solid-js";

import { evaluateMayhemAugments, searchAugments } from "../shared/ipc";
import type {
  AiProvider,
  AugmentEntry,
  InGameState,
  MatchDecision,
  MayhemAugmentSnapshot,
  MayhemPickAdvice,
} from "../shared/types";
import { createAugmentRanking, TopOfferedRarity } from "./AugmentRanking";
import { createMayhemAiController } from "./mayhem-ai";
import {
  AramModifiersBar,
  AugmentSearchBox,
  MayhemStatusBanner,
  OfferedAugmentCard,
  rarityLabel,
} from "./MayhemParts";

interface MayhemWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly aiProvider: AiProvider;
  readonly aiPrefsKey: string;
  readonly interactive: boolean;
  readonly expanded: boolean;
  readonly showTopAugments: boolean;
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
  readonly editingSlots: () => boolean;
  readonly activeSlot: () => number;
  readonly onFocusSlot: (slot: number) => void;
  readonly query: () => string;
  readonly searchResults: () => readonly AugmentEntry[];
  readonly onQueryChange: (nextQuery: string) => void;
  readonly onPickAugment: (aug: MayhemAugmentSnapshot) => void;
  readonly onAssignResult: (entry: AugmentEntry) => void;
}

function attachMayhemResetEffect(
  props: MayhemWidgetProps,
  onReset: (clearPicked: boolean) => void,
): void {
  let lastSig = "";
  let lastChamp = "";
  let lastTime = 0;

  createEffect(() => {
    const reset = props.game.activeChampion !== lastChamp || props.game.gameTimeSec < lastTime;
    lastChamp = props.game.activeChampion;
    lastTime = props.game.gameTimeSec;
    const sig = mayhemOfferedSignature(props.game);
    if (sig.length === 0) {
      lastSig = "";
      onReset(true);
      return;
    }
    if (reset || sig !== lastSig) {
      lastSig = sig;
      onReset(reset);
    }
  });
}

function createMayhemState(props: MayhemWidgetProps): MayhemController {
  const [customOffered, setCustomOffered] = createSignal<readonly MayhemAugmentSnapshot[] | null>(null);
  const [customPicked, setCustomPicked] = createSignal<readonly MayhemAugmentSnapshot[] | null>(null);
  const [customAdvice, setCustomAdvice] = createSignal<MayhemPickAdvice | null>(null);
  const [editingSlots, setEditingSlots] = createSignal(false);
  const [activeSlot, setActiveSlot] = createSignal(0);
  const [query, setQuery] = createSignal("");
  const [searchResults, setSearchResults] = createSignal<readonly AugmentEntry[]>([]);
  let searchSeq = 0;
  let evalSeq = 0;

  attachMayhemResetEffect(props, (clearPicked) => {
    evalSeq += 1;
    setCustomOffered(null);
    setCustomAdvice(null);
    setEditingSlots(false);
    if (clearPicked) {
      setCustomPicked(null);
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
    const slot = activeSlot();
    const nextList = replaceAugmentSlot(offered(), slot, entry);
    setCustomOffered(nextList);
    setQuery("");
    setSearchResults([]);
    setEditingSlots(slot < 2);
    setActiveSlot((slot + 1) % 3);
    reevaluate(nextList, picked());
  };

  return {
    offered,
    picked,
    rerolls,
    customAdvice,
    editingSlots,
    activeSlot,
    onFocusSlot: (slot) => { setActiveSlot(slot); },
    query,
    searchResults,
    onQueryChange,
    onPickAugment,
    onAssignResult,
  };
}

export function MayhemWidget(props: MayhemWidgetProps): JSX.Element {
  const s = createMayhemState(props);
  const ai = createMayhemAiController({
    provider: () => props.aiProvider,
    prefsKey: () => props.aiPrefsKey,
    offered: s.offered,
    picked: s.picked,
    rerolls: s.rerolls,
    pauseAuto: s.editingSlots,
  });
  const ranking = createAugmentRanking(() => (props.showTopAugments ? props.game : null));
  const activeAdvice = (): MayhemPickAdvice | null => s.customAdvice() ?? props.decision?.mayhemAdvice ?? null;

  return (
    <section class="scio-surface relative w-max space-y-1.5 rounded-box px-2 py-1.5">
      <Show
        when={props.game.mayhem !== null}
        fallback={
          <div class="flex items-center gap-2">
            <span class="scio-label">ARAM</span>
            <Show when={props.game.aramModifiers}>{(mods) => <AramModifiersBar mods={mods()} />}</Show>
          </div>
        }
      >
        <MayhemStatusBanner
          picked={s.picked()}
          rerolls={s.rerolls()}
          advice={activeAdvice()}
          aiAdvice={ai.advice()}
          aiFallback={ai.fallbackReason()}
          aiExhausted={ai.exhausted()}
          aiProvider={props.aiProvider}
          aiLoading={ai.loading()}
          mods={props.game.aramModifiers}
          onRequestAi={ai.requestManual}
          onReroll={props.onRerollAugments}
        />
        <div class="grid grid-cols-[repeat(3,8.5rem)] gap-1.5 pt-1">
          <For each={s.offered()}>
            {(aug, idx) => (
              <OfferedAugmentCard
                augment={aug}
                evaluation={activeAdvice()?.evaluations[idx()]}
                aiScore={ai.advice()?.scores[idx()]}
                isAiPick={ai.advice()?.recommendedIndex === idx()}
                activeSlot={props.interactive && s.activeSlot() === idx()}
                isBest={activeAdvice()?.bestIndex === idx() && activeAdvice()?.shouldReroll === false}
                expanded={props.expanded}
                onFocusSlot={() => { s.onFocusSlot(idx()); }}
                onPick={() => { s.onPickAugment(aug); }}
              />
            )}
          </For>
        </div>
        <Show when={props.showTopAugments && props.expanded}>
          <TopOfferedRarity synergies={ranking()} offered={s.offered()} picked={s.picked()} />
        </Show>
        <Show when={props.interactive}>
          <AugmentSearchBox
            activeSlot={s.activeSlot()}
            query={s.query()}
            results={s.searchResults()}
            onQueryChange={s.onQueryChange}
            onSelectSlot={s.onFocusSlot}
            onPickResult={s.onAssignResult}
          />
        </Show>
      </Show>
    </section>
  );
}
