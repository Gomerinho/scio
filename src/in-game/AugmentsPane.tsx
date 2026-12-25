import { createSignal, For, Index, Show, type JSX } from "solid-js";

import { AugmentIcon, formatScore, rarityLabel } from "../overlay/MayhemParts";
import { createAugmentRanking, createMayhemAdvice, type MayhemController } from "../overlay/MayhemWidget";
import { formatWinRate } from "../shared/format";
import { Icon } from "../shared/Icon";
import { t } from "../shared/i18n";
import type { AugmentEntry, AugmentScoreAdvice, AugmentSynergy, InGameState, MatchDecision, MayhemAugmentEvaluation, MayhemAugmentSnapshot, MayhemPickAdvice } from "../shared/types";
import type { OverlayAiProps } from "../shared/store";
import { joinNames } from "./names";

const RARITIES: readonly AugmentEntry["rarity"][] = ["prismatic", "gold", "silver"];

function cardList(indices: readonly number[]): string {
  return `${indices.length === 1 ? t("la carte") : t("les cartes")} ${joinNames(indices.map((idx) => String(idx + 1)))}`;
}

function offerTitle(offered: readonly MayhemAugmentSnapshot[], picked: readonly MayhemAugmentSnapshot[], advice: MayhemPickAdvice | null): string {
  if (offered.length === 0) { return t("Aucune offre pour l'instant"); }
  const taken = offered.find((augment) => picked.some((entry) => entry.id === augment.id));
  if (taken !== undefined) { return `${t("Tu as pris")} ${taken.name}`; }
  if (advice?.shouldReroll === true) { return t("Relance avant de choisir"); }
  const best = offered[advice?.bestIndex ?? -1];
  if (advice === null || best === undefined) { return t("Tes augments proposés"); }
  return advice.rerollIndices.length === 0 ? `${t("Prends")} ${best.name}` : `${t("Garde")} ${best.name}, ${t("relance")} ${cardList(advice.rerollIndices)}`;
}

function cardMark(advice: MayhemPickAdvice | null, idx: number): string {
  if (advice?.rerollIndices.includes(idx) === true) { return t("À relancer"); }
  return advice?.bestIndex === idx && !advice.shouldReroll ? t("Meilleur choix") : "";
}

interface OfferedCardProps {
  readonly augment: MayhemAugmentSnapshot;
  readonly evaluation: MayhemAugmentEvaluation | undefined;
  readonly aiScore: AugmentScoreAdvice | undefined;
  readonly aiPick: boolean;
  readonly mark: string;
  readonly best: boolean;
  readonly taken: boolean;
  readonly onTake: () => void;
  readonly onFix: () => void;
}

function OfferedCard(props: OfferedCardProps): JSX.Element {
  const rating = (): string => [t(props.augment.tier), props.evaluation === undefined ? "" : `${props.evaluation.tier} ${formatScore(props.evaluation.score)}`].filter((part) => part !== "").join(", ");
  return (
    <li class="flex min-w-0 flex-col rounded-sm p-4" classList={{ "bg-base-300": props.best, "bg-panel": !props.best }}>
      <AugmentIcon augment={props.augment} size={48} />
      <h3 class="mt-3 leading-5 font-semibold break-words">{props.augment.name}</h3>
      <p class="mt-1 text-xs text-muted tabular-nums">{rating()}</p>
      <p class="mt-2 min-h-4 text-xs font-semibold">{props.mark}</p>
      <Show when={props.aiScore}>
        {(ai) => <p class="text-xs text-muted tabular-nums">{props.aiPick ? t("Choix de l'IA") : t("Avis de l'IA")} {formatScore(ai().score)}</p>}
      </Show>
      <p class="mt-2 mb-4 text-xs text-muted">{props.aiScore?.microReason ?? props.evaluation?.reason ?? props.augment.summary}</p>
      <button
        type="button" disabled={props.taken}
        class="mt-auto inline-flex h-9 items-center justify-center gap-2 rounded-sm font-semibold"
        classList={{ "bg-signal text-signal-ink hover:brightness-110": props.best && !props.taken, "border border-frame bg-base-300 hover:border-muted": !props.best && !props.taken, "text-muted": props.taken }}
        onClick={() => { props.onTake(); }}
      >
        <Show when={props.taken} fallback={t("Je l'ai pris")}><Icon name="check" size={16} />{t("Pris")}</Show>
      </button>
      <button type="button" class="mt-2 h-6 text-xs text-muted underline underline-offset-4 hover:text-base-content" onClick={() => { props.onFix(); }}>{t("Corriger la carte")}</button>
    </li>
  );
}

function FixCard(props: { readonly mayhem: MayhemController; readonly onClose: () => void }): JSX.Element {
  const assign = (entry: AugmentEntry): void => { props.mayhem.onAssignResult(entry); props.onClose(); };
  return (
    <form
      class="mt-4 rounded-sm bg-panel p-4"
      onSubmit={(event) => {
        event.preventDefault();
        const first = props.mayhem.searchResults()[0];
        if (first !== undefined) { assign(first); }
      }}
    >
      <label class="flex flex-wrap items-center gap-3 font-semibold">
        {t("Remplacer la carte")} {props.mayhem.activeSlot() + 1}
        <input
          ref={(el) => { queueMicrotask(() => { el.focus(); }); }}
          type="text" class="scio-field min-w-0 flex-1 border border-frame font-normal" value={props.mayhem.query()} placeholder={t("Nom de l'augment")}
          onInput={(event) => { props.mayhem.onQueryChange(event.currentTarget.value); }}
        />
        <button type="button" class="font-semibold text-muted hover:text-base-content" onClick={() => { props.mayhem.onQueryChange(""); props.onClose(); }}>{t("Annuler")}</button>
      </label>
      <ul class="mt-3 grid grid-cols-2 gap-1 empty:hidden">
        <For each={props.mayhem.searchResults().slice(0, 6)}>
          {(entry) => (
            <li>
              <button type="button" class="flex w-full items-center gap-2 rounded-sm p-1 text-left hover:bg-base-300" onClick={() => { assign(entry); }}>
                <AugmentIcon augment={{ id: entry.apiName, name: entry.name, tier: rarityLabel(entry.rarity) }} size={24} />
                {entry.name}
              </button>
            </li>
          )}
        </For>
      </ul>
    </form>
  );
}

function RankingColumn(props: { readonly rarity: AugmentEntry["rarity"]; readonly augments: readonly AugmentSynergy[] }): JSX.Element {
  return (
    <Show when={props.augments.length > 0}>
      <div class="min-w-0">
        <h3 class="text-muted">{t(rarityLabel(props.rarity))}</h3>
        <ol class="mt-2 space-y-2">
          <For each={props.augments}>
            {(augment) => (
              <li class="flex min-w-0 items-center gap-2">
                <AugmentIcon augment={{ id: String(augment.augmentId ?? augment.apiName), name: augment.name, tier: rarityLabel(props.rarity) }} size={32} />
                <span class="min-w-0 leading-4">
                  <span class="block font-semibold break-words">{augment.name}</span>
                  <Show when={augment.winRate}>{(rate) => <span class="block text-xs text-muted tabular-nums">{formatWinRate(rate())} WR</span>}</Show>
                </span>
              </li>
            )}
          </For>
        </ol>
      </div>
    </Show>
  );
}

function Ranking(props: { readonly game: InGameState; readonly picked: readonly MayhemAugmentSnapshot[] }): JSX.Element {
  const ranking = createAugmentRanking(() => props.game);
  const left = (rarity: AugmentEntry["rarity"]): readonly AugmentSynergy[] =>
    ranking().filter((augment) => augment.rarity === rarity && !props.picked.some((taken) => taken.id === augment.apiName || taken.name === augment.name));
  return (
    <Show when={ranking().length > 0}>
      <section class="mt-8">
        <h2 class="text-lg font-semibold">{t("Classement pour ton champion")}</h2>
        <div class="mt-3 grid grid-cols-3 gap-2"><For each={RARITIES}>{(rarity) => <RankingColumn rarity={rarity} augments={left(rarity)} />}</For></div>
      </section>
    </Show>
  );
}

export function AugmentsPane(props: { readonly game: InGameState; readonly decision: MatchDecision | null; readonly mayhem: MayhemController; readonly ai: OverlayAiProps }): JSX.Element {
  const { ai, activeAdvice, aiAdvice } = createMayhemAdvice(() => props.mayhem, {
    get decision() { return props.decision; },
    get aiProvider() { return props.ai.provider; },
    get aiPrefsKey() { return props.ai.prefsKey; },
  });
  const [fixing, setFixing] = createSignal(false);
  const isBest = (idx: number): boolean => activeAdvice()?.bestIndex === idx && activeAdvice()?.shouldReroll === false;
  return (
    <div>
      <section>
        <h2 class="text-title">{offerTitle(props.mayhem.offered(), props.mayhem.picked(), activeAdvice())}</h2>
        <div class="mt-1 flex min-h-5 items-center justify-between gap-4">
          <p class="text-muted tabular-nums">{props.mayhem.offered().length === 0 ? props.game.mayhem?.detectionNote : `${t("Relances restantes :")} ${String(props.mayhem.rerolls())}`}</p>
          <Show when={props.ai.provider !== "off" && props.mayhem.offered().length > 0}>
            <button type="button" class="font-semibold underline underline-offset-4 disabled:text-muted disabled:no-underline" disabled={ai.loading() || ai.exhausted()} title={ai.fallbackReason() ?? undefined} onClick={() => { ai.requestManual(); }}>
              {t("Demander l'avis de l'IA")}
            </button>
          </Show>
        </div>
        <ul class="mt-4 grid grid-cols-3 gap-2 empty:hidden">
          <Index each={props.mayhem.offered()}>
            {(augment, idx) => (
              <OfferedCard
                augment={augment()} evaluation={activeAdvice()?.evaluations[idx]} aiScore={aiAdvice()?.scores[idx]} aiPick={aiAdvice()?.recommendedIndex === idx}
                mark={cardMark(activeAdvice(), idx)} best={isBest(idx)} taken={props.mayhem.picked().some((taken) => taken.id === augment().id)}
                onTake={() => { props.mayhem.onPickAugment(augment()); }}
                onFix={() => { props.mayhem.onFocusSlot(idx); setFixing(true); }}
              />
            )}
          </Index>
        </ul>
        <Show when={fixing()}><FixCard mayhem={props.mayhem} onClose={() => { setFixing(false); }} /></Show>
      </section>
      <Ranking game={props.game} picked={props.mayhem.picked()} />
    </div>
  );
}
