import { createSignal, For, Index, Show, type JSX } from "solid-js";

import { AugmentRankingPanel, createAugmentRanking, MayhemWidget } from "../overlay/MayhemWidget";
import { OverlayView, type ItemAdvisorAiProps } from "../overlay/OverlayView";
import { SegmentedControl } from "../shared/SegmentedControl";
import type { ScioStore } from "../shared/store";
import type { InGameState, MatchDecision, SkillKey, SkillRanks, SkillStep, WinRate } from "../shared/types";
import { BuildList } from "./BuildList";
import { ChampionColumn, EnemyBand } from "./EnemyBand";
import { LaneOpponent } from "./LaneOpponent";

interface InGameViewProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly matchups: readonly WinRate[];
  readonly ai: ItemAdvisorAiProps;
  readonly onSelectTargetItem: (itemId: number) => void;
  readonly onSelectBuildPage: (pageId: string) => void;
  readonly onRerollAugments: () => void;
}

const KEYS: readonly SkillKey[] = ["Q", "W", "E", "R"];
const PIPS = 5;
const ULT_PIPS = 3;

export function overlayAiProps(store: ScioStore): ItemAdvisorAiProps {
  return {
    provider: store.config().ai.provider,
    prefsKey: store.aiPrefsKey(),
    envelope: store.aiMatchAdvice(),
    loading: store.aiLoading(),
    onRequest: () => { void store.requestAiMatchAdvice(); },
  };
}

function ranksFromOrder(order: readonly SkillKey[], level: number): SkillRanks {
  const taken = order.slice(0, level);
  const count = (key: SkillKey): number => taken.filter((skill) => skill === key).length;
  return { q: count("Q"), w: count("W"), e: count("E"), r: count("R") };
}

function rankOf(ranks: SkillRanks, key: SkillKey): number {
  const byKey: Readonly<Record<SkillKey, number>> = { Q: ranks.q, W: ranks.w, E: ranks.e, R: ranks.r };
  return byKey[key];
}

function SkillsBlock(props: { readonly ranks: SkillRanks | null; readonly order: readonly SkillKey[]; readonly level: number; readonly upcoming: readonly SkillStep[] }): JSX.Element {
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
                  <i class="h-1.5 flex-1 rounded-[2px]" classList={{ invisible: key === "R" && idx >= ULT_PIPS, "bg-base-content": idx < rankOf(ranks(), key), "bg-base-300": idx >= rankOf(ranks(), key) }} />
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
              <div class="flex flex-col items-center gap-1 rounded-lg border py-[7px]" classList={{ "border-base-content bg-base-content text-base-100": idx === 0, "border-line bg-panel": idx > 0 }}>
                <small class="text-[10px] tabular-nums" classList={{ "text-base-100/60": idx === 0, "text-muted": idx > 0 }}>{step().level}</small>
                <b class="font-display text-[15px] font-bold" classList={{ "text-gold": step().key === "R" && idx > 0 }}>{step().key}</b>
              </div>
            )}
          </Index>
        </div>
      </Show>
    </div>
  );
}

function GamePane(props: { readonly view: InGameViewProps; readonly decision: MatchDecision }): JSX.Element {
  const level = (): number => props.view.game.players.find((player) => player.isLocalPlayer)?.level ?? 1;
  return (
    <>
      <EnemyBand threat={props.decision.threat} counters={props.decision.itemization.enemyCounters} />
      <div class="grid border-t border-line lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <section class="pt-5 lg:pr-6">
          <h2 class="scio-label mb-1.5">Ton build</h2>
          <BuildList game={props.view.game} decision={props.decision} onSelectItem={props.view.onSelectTargetItem} onSelectPage={props.view.onSelectBuildPage} />
        </section>
        <section class="mt-5 border-t border-line pt-5 lg:mt-0 lg:border-t-0 lg:border-l lg:pl-6">
          <h2 class="scio-label mb-3">Compétences</h2>
          <SkillsBlock ranks={props.view.game.skillRanks} order={props.decision.skillOrder} level={level()} upcoming={props.decision.upcomingSkills} />
          <LaneOpponent game={props.view.game} decision={props.decision} matchups={props.view.matchups} />
        </section>
      </div>
    </>
  );
}

function InGameView(props: InGameViewProps): JSX.Element {
  const [pane, setPane] = createSignal<"game" | "augments">("game");
  const showAugments = (): boolean => props.game.mayhem !== null && pane() === "augments";
  const ranking = createAugmentRanking(() => props.game);
  return (
    <div class="-mt-3.5 -mr-5 -mb-3.5 -ml-7 grid h-[calc(100%+1.75rem)] grid-cols-[250px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] lg:grid-cols-[330px_minmax(0,1fr)]">
      <ChampionColumn game={props.game} />
      <div class="min-h-0 min-w-0 space-y-3.5 overflow-y-auto pt-5 pr-5 pb-4 pl-[22px]">
        <Show when={props.game.mayhem !== null}>
          <SegmentedControl ariaLabel="Vue de la partie" segments={[{ id: "game", label: "Partie" }, { id: "augments", label: "Augments" }]} value={pane()} onChange={(id) => { setPane(id); }} />
        </Show>
        <Show
          when={!showAugments()}
          fallback={
            <>
              <Show when={props.game.aramModifiers !== null}>
                <MayhemWidget game={props.game} decision={props.decision} aiProvider={props.ai.provider} aiPrefsKey={props.ai.prefsKey} interactive badges={false} expanded showTopAugments={false} onRerollAugments={props.onRerollAugments} />
              </Show>
              <Show when={props.game.mayhem !== null && ranking().length > 0}>
                <AugmentRankingPanel champion={props.game.activeChampion} synergies={ranking()} />
              </Show>
            </>
          }
        >
          <Show when={props.decision} fallback={<p class="py-6 text-sm text-muted">Calcul des recommandations…</p>}>
            {(decision) => <GamePane view={props} decision={decision()} />}
          </Show>
        </Show>
      </div>
    </div>
  );
}

export function InGameTab(props: { readonly store: ScioStore; readonly matchups: readonly WinRate[] }): JSX.Element {
  const editing = (): boolean => props.store.overlayMode() === "edit";
  return (
    <div class="h-full">
      <Show
        when={editing() ? null : props.store.snapshot().inGame}
        fallback={
          <OverlayView
            state={props.store.snapshot().inGame} decision={props.store.decision()} ai={overlayAiProps(props.store)}
            config={props.store.config().overlay} mode={props.store.overlayMode()} hoveredWidget={null} isStandaloneWindow={false}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
            onRerollAugments={() => void props.store.rerollAugments()}
            onUpdateOverlayConfig={(overlay) => { void props.store.updateConfig({ ...props.store.config(), overlay }); }}
            onSetMode={(mode) => void props.store.setOverlayMode(mode)}
          />
        }
      >
        {(game) => (
          <InGameView
            game={game()} decision={props.store.decision()} matchups={props.matchups} ai={overlayAiProps(props.store)}
            onSelectTargetItem={(id) => { props.store.selectTargetItem(id); }}
            onSelectBuildPage={(pageId) => { props.store.selectBuildPage(props.store.championId(), pageId); }}
            onRerollAugments={() => void props.store.rerollAugments()}
          />
        )}
      </Show>
    </div>
  );
}
