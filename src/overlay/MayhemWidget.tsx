import { createEffect, createSignal, For, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";

import { Icon } from "../shared/Icon";
import { evaluateMayhemAugments, searchAugments } from "../shared/ipc";
import type { AiProvider, AugmentAdvice, AugmentEntry, InGameState, MatchDecision, MayhemAugmentSnapshot, MayhemPickAdvice, OfferedCard } from "../shared/types";
import { createAugmentRanking, TopOfferedRarity } from "./AugmentRanking";
export { createAugmentRanking };
import { createMayhemAiController, type MayhemAiController } from "./mayhem-ai";
import { AramModifiersBar, AugmentSearchBox, formatScore, MayhemStatusBanner, OfferedAugmentCard, rarityLabel } from "./MayhemParts";

interface MayhemWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly aiProvider: AiProvider;
  readonly aiPrefsKey: string;
  readonly interactive: boolean;
  readonly badges: boolean;
  readonly expanded: boolean;
  readonly showTopAugments: boolean;
  readonly onRerollAugments: () => void;
}

const BADGE_BOTTOM_VH = 16;
const REROLL_CHIP_TOP_VH = 72.5;
const cardAnchor = (card: OfferedCard): JSX.CSSProperties => ({ left: `${String(card.centerPermille / 10)}%`, "max-width": `${String(card.widthPermille / 10)}%` });

function AugmentCardBadges(props: { readonly cards: readonly OfferedCard[]; readonly advice: MayhemPickAdvice | null; readonly aiPick: number | null }): JSX.Element {
  return (
    <Show when={props.advice}>
      {(advice) => (
        <div class="pointer-events-none fixed inset-0">
          <For each={props.cards}>
            {(card, idx) => (
              <>
                <Show when={advice().evaluations[idx()]}>
                  {(ev) => (
                    <Show when={ev().id.length > 0}>
                      {(() => {
                        const best = (): boolean => advice().bestIndex === idx() && !advice().shouldReroll;
                        return (
                          <div
                            class="scio-toast absolute flex -translate-x-1/2 -translate-y-full flex-col items-center gap-1 rounded-box border bg-base-100/90 px-2 py-1 text-center"
                            classList={{ "border-success/80": best(), "border-frame": !best() }}
                            style={{ ...cardAnchor(card), top: `${String(BADGE_BOTTOM_VH)}vh` }}
                          >
                            <span class="flex items-baseline gap-2 leading-none font-semibold tabular-nums">
                              <span classList={{ "text-[16px] text-success": best(), "text-[12px]": !best() }}>{ev().tier} {formatScore(ev().score)}</span>
                              <Show when={best()}><span class="text-[12px] text-success">Meilleur</span></Show>
                            </span>
                            <Show when={props.aiPick === idx()}><span class="text-[10px] font-semibold text-secondary">Choix IA</span></Show>
                            <span class="line-clamp-2 w-full text-[10px] leading-tight text-base-content/70">{ev().reason}</span>
                          </div>
                        );
                      })()}
                    </Show>
                  )}
                </Show>
                <Show when={advice().rerollIndices.includes(idx())}>
                  <span class="absolute inline-flex -translate-x-1/2 items-center gap-1 rounded-box border border-warning/80 bg-base-100/90 px-2 py-0.5 text-[12px] font-semibold text-warning" style={{ ...cardAnchor(card), top: `${String(REROLL_CHIP_TOP_VH)}vh` }}>
                    <Icon name="reroll" size={12} />Relance
                  </span>
                </Show>
              </>
            )}
          </For>
        </div>
      )}
    </Show>
  );
}

function replaceAugmentSlot(offered: readonly MayhemAugmentSnapshot[], slot: number, entry: AugmentEntry): readonly MayhemAugmentSnapshot[] {
  const list = [...offered];
  const replacement: MayhemAugmentSnapshot = { id: entry.apiName, name: entry.name, tier: rarityLabel(entry.rarity), summary: entry.description };
  while (list.length <= slot) { list.push(replacement); }
  list[slot] = replacement;
  return list;
}

const mayhemOfferedSignature = (game: InGameState): string =>
  game.mayhem === null ? "" : `${game.mayhem.offeredAugments.map((entry) => entry.id).join(",")}#${String(game.mayhem.rerollsRemaining)}`;

const describesOffer = (ids: readonly string[], offered: readonly MayhemAugmentSnapshot[]): boolean =>
  ids.length === offered.length && offered.every((aug, idx) => aug.id === ids[idx]);

function attachMayhemResetEffect(props: Pick<MayhemWidgetProps, "game">, onReset: (clearPicked: boolean) => void): void {
  let lastSig = "";
  let lastChamp = "";
  let lastTime = 0;
  createEffect(() => {
    const reset = props.game.activeChampion !== lastChamp || props.game.gameTimeSec < lastTime;
    lastChamp = props.game.activeChampion;
    lastTime = props.game.gameTimeSec;
    const sig = mayhemOfferedSignature(props.game);
    if (sig.length === 0) { lastSig = ""; onReset(true); return; }
    if (reset || sig !== lastSig) { lastSig = sig; onReset(reset); }
  });
}

export interface MayhemController {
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

export function createMayhemState(props: Pick<MayhemWidgetProps, "game">): MayhemController {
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
    if (clearPicked) { setCustomPicked(null); }
  });

  const offered = (): readonly MayhemAugmentSnapshot[] => customOffered() ?? props.game.mayhem?.offeredAugments ?? [];
  const picked = (): readonly MayhemAugmentSnapshot[] => customPicked() ?? props.game.mayhem?.pickedAugments ?? [];
  const rerolls = (): number => props.game.mayhem?.rerollsRemaining ?? 0;

  const reevaluate = (nextOffered: readonly MayhemAugmentSnapshot[], nextPicked: readonly MayhemAugmentSnapshot[]): void => {
    const seq = ++evalSeq;
    const available = (props.game.mayhem?.cards ?? []).map((card) => card.rerollAvailable);
    void evaluateMayhemAugments(nextOffered, nextPicked, rerolls(), available).then((res) => {
      if (seq === evalSeq && res !== null) { setCustomAdvice(res); }
    });
  };
  const onQueryChange = (nextQuery: string): void => {
    setQuery(nextQuery);
    const seq = ++searchSeq;
    if (nextQuery.trim().length === 0) { setSearchResults([]); return; }
    void searchAugments(nextQuery).then((res) => { if (seq === searchSeq) { setSearchResults(res); } });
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
  return { offered, picked, rerolls, customAdvice, editingSlots, activeSlot, onFocusSlot: (slot: number) => { setActiveSlot(slot); }, query, searchResults, onQueryChange, onPickAugment, onAssignResult };
}

interface MayhemAdvice {
  readonly ai: MayhemAiController;
  readonly activeAdvice: () => MayhemPickAdvice | null;
  readonly aiAdvice: () => AugmentAdvice | null;
}

export function createMayhemAdvice(mayhem: () => MayhemController, props: Pick<MayhemWidgetProps, "decision" | "aiProvider" | "aiPrefsKey">): MayhemAdvice {
  const ai = createMayhemAiController({
    provider: () => props.aiProvider, prefsKey: () => props.aiPrefsKey,
    offered: () => mayhem().offered(), picked: () => mayhem().picked(), rerolls: () => mayhem().rerolls(), pauseAuto: () => mayhem().editingSlots(),
  });
  const activeAdvice = (): MayhemPickAdvice | null => {
    const advice = mayhem().customAdvice() ?? props.decision?.mayhemAdvice ?? null;
    return advice !== null && describesOffer(advice.evaluations.map((item) => item.id), mayhem().offered()) ? advice : null;
  };
  const aiAdvice = (): AugmentAdvice | null => {
    const advice = ai.advice();
    return advice !== null && describesOffer(advice.scores.map((item) => item.augmentId), mayhem().offered()) ? advice : null;
  };
  return { ai, activeAdvice, aiAdvice };
}

export function MayhemWidget(props: MayhemWidgetProps): JSX.Element {
  const s = createMayhemState(props);
  const { ai, activeAdvice, aiAdvice } = createMayhemAdvice(() => s, props);
  const ranking = createAugmentRanking(() => (props.showTopAugments ? props.game : null));

  return (
    <Show
      when={!props.badges}
      fallback={<Portal><AugmentCardBadges cards={props.game.mayhem?.cards ?? []} advice={activeAdvice()} aiPick={aiAdvice()?.recommendedIndex ?? null} /></Portal>}
    >
      <section class="scio-surface relative w-max max-w-full space-y-2 rounded-box p-2">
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
            picked={s.picked()} rerolls={s.rerolls()} advice={activeAdvice()} aiAdvice={aiAdvice()}
            aiFallback={ai.fallbackReason()} aiExhausted={ai.exhausted()} aiProvider={props.aiProvider}
            aiLoading={ai.loading()} onRequestAi={ai.requestManual} onReroll={props.onRerollAugments}
          />
          <Show when={s.offered().length === 0 && props.game.mayhem?.detectionNote}>
            {(note) => <p class="max-w-[25.5rem] text-[12px] leading-snug text-warning">{note()}</p>}
          </Show>
          <div class="grid grid-cols-[repeat(3,8.5rem)] gap-2">
            <For each={s.offered()}>
              {(aug, idx) => (
                <OfferedAugmentCard
                  augment={aug}
                  evaluation={activeAdvice()?.evaluations[idx()]}
                  aiScore={aiAdvice()?.scores[idx()]}
                  isAiPick={aiAdvice()?.recommendedIndex === idx()}
                  activeSlot={props.interactive && s.activeSlot() === idx()}
                  isBest={activeAdvice()?.bestIndex === idx() && activeAdvice()?.shouldReroll === false}
                  rerollHint={activeAdvice()?.rerollIndices.includes(idx()) === true}
                  expanded={props.expanded}
                  onFocusSlot={() => { s.onFocusSlot(idx()); }}
                  onPick={() => { s.onPickAugment(aug); }}
                />
              )}
            </For>
          </div>
          <Show when={props.game.aramModifiers}>{(mods) => <AramModifiersBar mods={mods()} />}</Show>
          <Show when={props.showTopAugments && props.expanded}>
            <TopOfferedRarity synergies={ranking()} offered={s.offered()} picked={s.picked()} />
          </Show>
          <Show when={props.interactive}>
            <AugmentSearchBox activeSlot={s.activeSlot()} query={s.query()} results={s.searchResults()} onQueryChange={s.onQueryChange} onSelectSlot={s.onFocusSlot} onPickResult={s.onAssignResult} />
          </Show>
        </Show>
      </section>
    </Show>
  );
}
