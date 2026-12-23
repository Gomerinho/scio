import { For, Show, type JSX } from "solid-js";

import { language, t } from "../shared/i18n";
import type { Grouping, MatchDebrief, Party, PlayerScore, ScoreLine, ScoreReason } from "../shared/types";
import { partyOf, PartyShape } from "../shared/PartyShape";
import { rankLabel, RankSeal, rankTone } from "../shared/RankSeal";
import { isAram } from "./DebriefParts";

const HIGH_NOTE = 64;
const LOW_NOTE = 36;
const PARTY_WORDS: Readonly<Record<number, string>> = { 2: "duo probable", 3: "trio probable", 4: "groupe de 4 probable", 5: "groupe de 5 probable" };

export const kilo = (value: number): string => `${(value / 1000).toFixed(1).replace(".", ",")} k`;
export const playerName = (line: ScoreLine): string => (line.name === "" ? line.champion : line.name);
export const partyWord = (party: Party): string => t(PARTY_WORDS[party.size] ?? "groupe probable");

export function placeLabel(place: number): string {
  if (language() === "en") { return `#${String(place)}`; }
  return place === 1 ? "1er" : `${String(place)}e`;
}

export function missingScoreText(debrief: MatchDebrief): string | null {
  if (debrief.record.timeline.scoreboard.length === 0 || debrief.scores.length > 0) { return null; }
  return isAram(debrief.record) ? t("Note ARAM en réglage.") : t("Pas de note : données incomplètes pour cette partie.");
}

export function ScoreNote(props: { readonly score: PlayerScore }): JSX.Element {
  const high = (): boolean => props.score.value >= HIGH_NOTE;
  const low = (): boolean => props.score.value <= LOW_NOTE;
  return (
    <span
      class="font-display text-[14px] tabular-nums"
      classList={{ "text-success": high(), "text-warning": low(), "text-base-content": !high() && !low() }}
      title={`${t("Scio Score :")} ${String(props.score.value)} ${t("sur 100")}`}
    >
      {props.score.value}
    </span>
  );
}

interface ReasonText { readonly text: string; readonly detail: string }

const roleDetail = (expected: string): string => `${expected} ${t("attendus à ce poste")}`;
const share = (reason: ScoreReason, what: string): ReasonText => ({ text: `${String(reason.value)} % ${what}`, detail: roleDetail(`${String(reason.expected)} %`) });

const REASON_TEXT: Readonly<Record<ScoreReason["kind"], (reason: ScoreReason) => ReasonText>> = {
  kills: (reason) => share(reason, t("des kills")),
  damage: (reason) => share(reason, t("des dégâts")),
  damageAndHealing: (reason) => share(reason, t("des dégâts et soins")),
  protection: (reason) => share(reason, t("de l'absorption")),
  objectives: (reason) => share(reason, t("des objectifs")),
  deaths: (reason) => ({ text: `${String(reason.value)} ${reason.value > 1 ? t("morts") : t("mort")}`, detail: `${t("moyenne de la partie :")} ${String(reason.expected)}` }),
  gold: (reason) => ({ text: `${kilo(reason.value)} ${t("d'or")}`, detail: roleDetail(kilo(reason.expected)) }),
  vision: (reason) => ({ text: `${String(reason.value)} ${t("de vision")}`, detail: roleDetail(String(reason.expected)) }),
};

export function ScoreReasons(props: { readonly reasons: readonly ScoreReason[]; readonly inline?: boolean }): JSX.Element {
  return (
    <ul class="flex text-[12px] text-base-content/80" classList={{ "flex-col gap-0.5": props.inline !== true, "flex-wrap gap-x-4 gap-y-1": props.inline === true }}>
      <For each={props.reasons}>
        {(reason) => (
          <li class="flex items-center gap-1.5 whitespace-nowrap tabular-nums" title={REASON_TEXT[reason.kind](reason).detail}>
            <svg viewBox="0 0 8 8" width="8" height="8" class={reason.good ? "shrink-0 text-success" : "shrink-0 text-warning"} role="img" aria-label={reason.good ? t("Au-dessus") : t("En dessous")}>
              <path d={reason.good ? "M4 1 7.5 7H.5Z" : "M4 7 .5 1h7Z"} fill="currentColor" />
            </svg>
            {REASON_TEXT[reason.kind](reason).text}
          </li>
        )}
      </For>
    </ul>
  );
}

export function PlayerRank(props: { readonly line: ScoreLine }): JSX.Element {
  return (
    <Show when={props.line.rankRead} fallback={<span class="truncate text-muted">{t("Rang non lu")}</span>}>
      <RankSeal rank={props.line.rank} size={16} />
      <span class={`truncate ${rankTone(props.line.rank)}`} title={props.line.rank === null ? undefined : `${String(props.line.rank.lp)} LP`}>{rankLabel(props.line.rank)}</span>
    </Show>
  );
}

export function PlayerParty(props: { readonly party: Grouping | null }): JSX.Element {
  return (
    <Show when={partyOf(props.party)} fallback={<Show when={props.party === null}><span class="shrink-0 text-muted">{t("groupe non lu")}</span></Show>}>
      {(party) => <span class="flex shrink-0 items-center gap-1 text-base-content" title={t("Au moins deux parties récentes en commun")}><PartyShape party={party()} />{partyWord(party())}</span>}
    </Show>
  );
}
