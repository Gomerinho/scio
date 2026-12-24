import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import { tipOn } from "../shared/tip";
import type { MatchDebrief, MatchOutcome, PlayerScore, ScoreLine } from "../shared/types";
import { formatKda, isAram } from "./DebriefParts";
import { kilo, missingScoreText, placeLabel, PlayerParty, playerName, PlayerRank, ScoreNote, ScoreReasons } from "./ScoreParts";

const PLACES = ["premier", "deuxième", "troisième", "quatrième", "cinquième", "sixième", "septième", "huitième", "neuvième", "dernier"] as const;
const WIDE_ONLY = "@max-[760px]:hidden";
const CELL = "px-2 py-2 whitespace-nowrap";

interface Row { readonly line: ScoreLine; readonly score: PlayerScore | null }
interface Columns { readonly scored: boolean; readonly ranked: boolean; readonly vision: boolean }

function boardTitle(rows: readonly Row[]): string {
  const best = rows.find((row) => row.score?.place === 1)?.line;
  const mine = rows.find((row) => row.line.local)?.score;
  if (best === undefined) { return t("Les dix joueurs de la partie"); }
  if (best.local) { return t("Tu as fait la meilleure partie"); }
  const winner = `${best.champion} ${t("a fait la meilleure partie")}`;
  const place = mine === null || mine === undefined ? undefined : PLACES[mine.place - 1];
  return place === undefined ? winner : `${winner}, ${t("tu finis")} ${t(place)}`;
}

function PlayerRow(props: { readonly row: Row; readonly columns: Columns }): JSX.Element {
  const line = (): ScoreLine => props.row.line;
  const tip = tipOn(() => (
    <Show when={props.row.score} fallback={t("Poste inconnu, pas de note")}>
      {(score) => <><b class="font-semibold">{t("Ce qui fait la note")}</b><ScoreReasons reasons={score().reasons} /></>}
    </Show>
  ));
  return (
    <tr
      class="[&>td:first-child]:rounded-l-sm [&>td:last-child]:rounded-r-sm" classList={{ "bg-panel": line().local, "hover:bg-panel": !line().local }}
      onPointerMove={(event) => { if (props.columns.scored) { tip.onPointerMove(event); } }} onPointerLeave={() => { tip.onPointerLeave(); }}
    >
      <td class="py-2 pr-2 pl-2">
        <span class="flex min-w-0 items-center gap-3">
          <GameIcon src={championIconUrl(line().champion)} label={`${line().champion}, ${t("niveau")} ${String(line().level)}`} size={36} round />
          <span class="min-w-0">
            <span class="block truncate font-semibold">{line().local ? t("Toi") : playerName(line())}</span>
            <Show when={props.columns.ranked}>
              <span class="flex items-center gap-1 text-xs whitespace-nowrap"><PlayerRank line={line()} /><PlayerParty party={line().party} /></span>
            </Show>
          </span>
        </span>
      </td>
      <Show when={props.columns.scored}>
        <td class={CELL}>
          <Show when={props.row.score} fallback={<span class="text-xs text-muted">{t("sans note")}</span>}>
            {(score) => <><ScoreNote score={score()} /> <span class="text-xs text-muted">{placeLabel(score().place)}</span></>}
          </Show>
        </td>
      </Show>
      <td class={`${CELL} text-right`}>{formatKda(line())}</td>
      <td class={`${CELL} text-right`}>{line().creepScore}</td>
      <td class={`${CELL} text-right`}>{kilo(line().damageToChampions)}</td>
      <td class={`${CELL} text-right ${WIDE_ONLY}`}>{kilo(line().gold)}</td>
      <Show when={props.columns.vision}><td class={`${CELL} text-right ${WIDE_ONLY}`}>{line().visionScore}</td></Show>
      <td class="py-2 pr-2 pl-4 @max-[560px]:hidden">
        <span class="flex gap-1"><For each={line().items.slice(0, 6).filter((id) => id > 0)}>{(id) => <ItemIcon id={id} size={20} radius={2} />}</For></span>
      </td>
    </tr>
  );
}

function teamResult(outcome: MatchOutcome, ally: boolean): string {
  if (outcome === "unknown") { return ""; }
  return (outcome === "win") === ally ? t("Victoire") : t("Défaite");
}

function TeamRows(props: { readonly rows: readonly Row[]; readonly ally: boolean; readonly outcome: MatchOutcome; readonly columns: Columns }): JSX.Element {
  return (
    <tbody>
      <tr>
        <th scope="rowgroup" class="px-2 pt-6 pb-2 text-left text-sm font-semibold whitespace-nowrap">
          {props.ally ? t("Ton équipe") : t("Adversaires")} <span class="font-normal text-muted">{teamResult(props.outcome, props.ally)}</span>
        </th>
      </tr>
      <For each={props.rows}>{(row) => <PlayerRow row={row} columns={props.columns} />}</For>
    </tbody>
  );
}

export function Scoreboard(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const rows = (): readonly Row[] => props.debrief.record.timeline.scoreboard.map((line, index) => ({ line, score: props.debrief.scores[index] ?? null }));
  const columns = (): Columns => ({
    scored: props.debrief.scores.length > 0,
    ranked: rows().some(({ line }) => line.rankRead || line.party !== null),
    vision: !isAram(props.debrief.record),
  });
  const note = (): string =>
    [
      columns().scored ? t("Note Scio de 1 à 100, selon ce qu'on attend de chaque rôle.") : missingScoreText(props.debrief),
      columns().ranked ? null : t("Rangs et groupes non lus pendant cette partie."),
    ].filter((text) => text !== null).join(" ");
  return (
    <Show when={rows().length > 0} fallback={<p class="text-muted">{t("Tableau des joueurs non reçu du client pour cette partie.")}</p>}>
      <section class="@container">
        <h2 class="text-lg font-semibold">{boardTitle(rows())}</h2>
        <p class="mt-1 text-muted">{note()}</p>
        <table class="mt-6 w-full table-fixed border-separate border-spacing-0">
          <thead class="text-right text-xs text-muted">
            <tr>
              <th class="px-2 text-left font-normal"><span class="sr-only">{t("Joueur")}</span></th>
              <Show when={columns().scored}><th class="w-[84px] px-2 text-left font-normal">{t("Note")}</th></Show>
              <th class="w-[76px] px-2 font-normal">KDA</th>
              <th class="w-12 px-2 font-normal">CS</th>
              <th class="w-[72px] px-2 font-normal">{t("Dégâts")}</th>
              <th class={`w-[72px] px-2 font-normal ${WIDE_ONLY}`}>{t("Or")}</th>
              <Show when={columns().vision}><th class={`w-[60px] px-2 font-normal ${WIDE_ONLY}`}>{t("Vision")}</th></Show>
              <th class="w-[156px] pr-2 pl-4 text-left font-normal @max-[560px]:hidden">{t("Objets")}</th>
            </tr>
          </thead>
          <For each={[true, false]}>
            {(ally) => <TeamRows rows={rows().filter((row) => row.line.ally === ally)} ally={ally} outcome={props.debrief.record.outcome} columns={columns()} />}
          </For>
        </table>
      </section>
    </Show>
  );
}
