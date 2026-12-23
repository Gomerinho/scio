import { For, Show, type JSX } from "solid-js";

import { missingScoreText, partyWord, placeLabel, playerName, PlayerRank, ScoreNote, ScoreReasons } from "../post-game/ScoreParts";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { byParty, partyOf } from "../shared/PartyShape";
import type { Grouping, MatchDebrief, Party, PlayerScore, ScoreLine } from "../shared/types";

function scoreSentence(score: PlayerScore, lost: boolean): string {
  if (score.place > 1) { return `${t("sur 100,")} ${placeLabel(score.place)} ${t("note de la partie")}`; }
  const best = t("sur 100, meilleure note de la partie");
  return lost ? `${best} ${t("malgré la défaite")}` : best;
}

export function MyScore(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const mine = (): PlayerScore | null =>
    props.debrief.scores[props.debrief.record.timeline.scoreboard.findIndex((line) => line.local)] ?? null;
  return (
    <Show when={mine()} fallback={<Show when={missingScoreText(props.debrief)}>{(text) => <p class="text-[14px] text-base-content/70">{text()}</p>}</Show>}>
      {(score) => (
        <div class="space-y-1.5">
          <p class="flex items-baseline gap-2 text-[14px]"><ScoreNote score={score()} />{scoreSentence(score(), props.debrief.record.outcome === "loss")}</p>
          <ScoreReasons reasons={score().reasons} inline />
        </div>
      )}
    </Show>
  );
}

interface Foe { readonly line: ScoreLine; readonly score: PlayerScore | null; readonly party: Grouping | null }
interface Bracket { readonly party: Party | null; readonly start: number }

export function Foes(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const foes = (): readonly Foe[] =>
    byParty(
      props.debrief.record.timeline.scoreboard
        .map((line, index): Foe => ({ line, score: props.debrief.scores[index] ?? null, party: line.party }))
        .filter((foe) => !foe.line.ally),
    );
  const brackets = (): readonly Bracket[] =>
    foes().flatMap(({ party }, index) =>
      party === "alone" || (party !== null && partyOf(foes()[index - 1]?.party)?.id === party.id) ? [] : [{ party, start: index + 1 }]);
  const ranked = (): boolean => foes().some((foe) => foe.line.rankRead || foe.party !== null);
  return (
    <Show when={ranked() || foes().some((foe) => foe.score !== null)}>
      <section class="space-y-2">
        <h3 class="text-[12px] text-muted">{t("Adversaires")}</h3>
        <ul class="grid grid-cols-5 gap-x-2">
          <For each={foes()}>
            {(foe) => (
              <li class="min-w-0 space-y-1.5 pt-1 pl-1 text-[12px]">
                <span class="flex items-center gap-2.5">
                  <GameIcon src={championIconUrl(foe.line.champion)} label={`${foe.line.champion}, ${playerName(foe.line)}`} size={28} radius={6} class="ring-[1.5px] ring-error ring-offset-[1.5px] ring-offset-base-100" />
                  <Show when={foe.score}>{(score) => <ScoreNote score={score()} />}</Show>
                </span>
                <Show when={ranked()}><span class="flex min-w-0 items-center gap-1.5"><PlayerRank line={foe.line} /></span></Show>
              </li>
            )}
          </For>
        </ul>
        <Show when={ranked() && brackets().length > 0}>
          <div class="grid grid-cols-5 gap-x-2 text-[12px]">
            <For each={brackets()}>
              {(bracket) => (
                <span class="flex items-center gap-2 whitespace-nowrap" style={{ "grid-column": `${String(bracket.start)} / span ${String(bracket.party?.size ?? 1)}` }}>
                  <Show when={bracket.party} fallback={<span class="pl-1 text-muted">{t("groupe non lu")}</span>}>
                    {(party) => (
                      <>
                        <span class="h-1.5 flex-1 border-b border-l border-muted" />
                        {partyWord(party())}
                        <span class="h-1.5 flex-1 border-r border-b border-muted" />
                      </>
                    )}
                  </Show>
                </span>
              )}
            </For>
          </div>
        </Show>
      </section>
    </Show>
  );
}
