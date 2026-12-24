import { For, Show, type JSX } from "solid-js";

import { GamePortrait } from "../post-game/DebriefParts";
import { LevelSection } from "../post-game/Levels";
import { missingScoreText, partyWord, placeLabel, playerName, PlayerRank, ScoreNote, ScoreReasons } from "../post-game/ScoreParts";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { byParty, partyOf } from "../shared/PartyShape";
import { tipOn } from "../shared/tip";
import type { EloBracket, Finding, Grouping, MatchDebrief, Party, PlayerScore, ScoreLine } from "../shared/types";

function placeSentence(score: PlayerScore, lost: boolean): string {
  if (score.place > 1) { return `${t("sur 100,")} ${placeLabel(score.place)} ${t("note de la partie")}`; }
  const best = t("sur 100, meilleure note de la partie");
  return lost ? `${best} ${t("malgré la défaite")}` : best;
}

function MyScore(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const mine = (): PlayerScore | null =>
    props.debrief.scores[props.debrief.record.timeline.scoreboard.findIndex((line) => line.local)] ?? null;
  return (
    <Show when={mine()} fallback={<Show when={missingScoreText(props.debrief)}>{(text) => <p class="text-lg text-muted">{text()}</p>}</Show>}>
      {(score) => (
        <>
          <h2 class="flex items-baseline gap-2 text-lg font-semibold"><ScoreNote score={score()} />{placeSentence(score(), props.debrief.record.outcome === "loss")}</h2>
          <div class="mt-2"><ScoreReasons reasons={score().reasons} /></div>
        </>
      )}
    </Show>
  );
}

interface Foe { readonly line: ScoreLine; readonly score: PlayerScore | null; readonly party: Grouping | null }
interface Bracket { readonly party: Party; readonly start: number }

function FoeTile(props: { readonly foe: Foe; readonly ranked: boolean }): JSX.Element {
  const tip = tipOn(() => (
    <>
      <b class="font-semibold">{props.foe.line.champion}</b>, {playerName(props.foe.line)}
      <Show when={props.foe.score}>{(score) => <ScoreReasons reasons={score().reasons} />}</Show>
    </>
  ));
  return (
    <li class="min-w-0" {...tip}>
      <span class="flex items-center gap-2">
        <GameIcon src={championIconUrl(props.foe.line.champion)} label={props.foe.line.champion} title="" size={36} round />
        <Show when={props.foe.score}>{(score) => <ScoreNote score={score()} />}</Show>
      </span>
      <Show when={props.ranked}><span class="mt-2 flex min-w-0 items-center gap-1 text-xs"><PlayerRank line={props.foe.line} /></span></Show>
    </li>
  );
}

function Foes(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const foes = (): readonly Foe[] =>
    byParty(
      props.debrief.record.timeline.scoreboard
        .map((line, index): Foe => ({ line, score: props.debrief.scores[index] ?? null, party: line.party }))
        .filter((foe) => !foe.line.ally),
    );
  const brackets = (): readonly Bracket[] =>
    foes().flatMap(({ party }, index) => {
      const group = partyOf(party);
      return group === null || partyOf(foes()[index - 1]?.party)?.id === group.id ? [] : [{ party: group, start: index + 1 }];
    });
  const ranked = (): boolean => foes().some((foe) => foe.line.rankRead || foe.party !== null);
  return (
    <Show when={ranked() || foes().some((foe) => foe.score !== null)}>
      <div>
        <h2 class="text-lg font-semibold">{t("Adversaires")}</h2>
        <ul class="mt-4 grid grid-cols-5 gap-x-4"><For each={foes()}>{(foe) => <FoeTile foe={foe} ranked={ranked()} />}</For></ul>
        <div class="grid grid-cols-5 gap-x-4 text-xs">
          <For each={brackets()}>
            {(bracket) => (
              <span class="mt-2 flex items-center gap-2 whitespace-nowrap" style={{ "grid-column": `${String(bracket.start)} / span ${String(bracket.party.size)}` }}>
                <span class="h-0.5 flex-1 bg-base-300" />{partyWord(bracket.party)}<span class="h-0.5 flex-1 bg-base-300" />
              </span>
            )}
          </For>
        </div>
      </div>
    </Show>
  );
}

export function LastGame(props: { readonly debrief: MatchDebrief; readonly elo: EloBracket; readonly onOpenDebrief: () => void }): JSX.Element {
  const lead = (): Finding | undefined => props.debrief.findings[0];
  const headline = (): string => lead()?.text ?? props.debrief.gear?.title ?? `${t("Ta dernière partie avec")} ${props.debrief.record.champion}`;
  return (
    <>
      <GamePortrait record={props.debrief.record} />
      <section>
        <h1 class="max-w-[30em] text-title text-balance">{headline()}</h1>
        <Show when={lead()}>{(finding) => <p class="mt-2 max-w-[72ch] text-muted">{finding().advice}</p>}</Show>
        <button type="button" class="scio-cta mt-6" onClick={() => { props.onOpenDebrief(); }}>{t("Ouvrir le débrief")}</button>
      </section>
      <Show when={props.debrief.record.timeline.scoreboard.length > 0}>
        <section class="grid gap-x-12 gap-y-8 @3xl:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
          <div><MyScore debrief={props.debrief} /></div>
          <Foes debrief={props.debrief} />
        </section>
      </Show>
      <LevelSection debrief={props.debrief} elo={props.elo} compact />
    </>
  );
}
