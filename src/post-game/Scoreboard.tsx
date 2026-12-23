import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type { MatchDebrief, PlayerScore, ScoreLine } from "../shared/types";
import { formatKda, isAram } from "./DebriefParts";
import { kilo, missingScoreText, placeLabel, PlayerParty, playerName, PlayerRank, ScoreNote, ScoreReasons } from "./ScoreParts";

const extraColumn = (scored: boolean): string => (scored ? "@max-[960px]:hidden" : "@max-[680px]:hidden");

interface Row { readonly line: ScoreLine; readonly score: PlayerScore | null }

function ScoreCells(props: { readonly score: PlayerScore | null }): JSX.Element {
  return (
    <Show when={props.score} fallback={<td colSpan={2} class="px-1.5 text-muted">{t("Poste inconnu, pas de note")}</td>}>
      {(score) => (
        <>
          <td class="px-1.5 whitespace-nowrap">
            <span class="inline-flex items-baseline gap-1.5"><ScoreNote score={score()} /><span class="text-muted">{placeLabel(score().place)}</span></span>
          </td>
          <td class="px-1.5"><ScoreReasons reasons={score().reasons} /></td>
        </>
      )}
    </Show>
  );
}

function PlayerRow(props: { readonly row: Row; readonly maxDamage: number; readonly scored: boolean; readonly ranked: boolean; readonly aram: boolean }): JSX.Element {
  const line = (): ScoreLine => props.row.line;
  const share = (): number => (props.maxDamage > 0 ? line().damageToChampions / props.maxDamage : 0);
  return (
    <tr class="border-t border-line" classList={{ "bg-base-200": line().local }}>
      <td class="py-2 pr-1.5 pl-2.5">
        <span class="flex min-w-0 items-center gap-3">
          <GameIcon
            src={championIconUrl(line().champion)} label={`${line().champion}, ${t("niveau")} ${String(line().level)}`} size={32}
            round={line().ally} radius={line().ally ? undefined : 6}
            class={`ring-[1.5px] ring-offset-[1.5px] ring-offset-base-100 ${line().ally ? "ring-info" : "ring-error"}`}
          />
          <span class="min-w-0">
            <span class="block truncate text-[14px] font-medium text-base-content">{line().local ? t("Toi") : playerName(line())}</span>
            <Show when={props.ranked}>
              <span class="flex items-center gap-1.5 whitespace-nowrap"><PlayerRank line={line()} /><PlayerParty party={line().party} /></span>
            </Show>
          </span>
        </span>
      </td>
      <Show when={props.scored}><ScoreCells score={props.row.score} /></Show>
      <td class="px-1.5 text-right">{formatKda(line())}</td>
      <td class="px-1.5 text-right">{line().creepScore}</td>
      <td class="py-2 pr-2.5 pl-1.5">
        <span class="flex items-center justify-between gap-2">
          <span class="h-1 w-7 shrink-0 rounded-full bg-base-300">
            <span class="block h-full rounded-full" classList={{ "bg-base-content": line().local, "bg-base-content/40": !line().local }} style={{ width: `${String(Math.round(share() * 100))}%` }} />
          </span>
          {kilo(line().damageToChampions)}
        </span>
      </td>
      <td class={`px-1.5 text-right ${extraColumn(props.scored)}`}>{kilo(line().gold)}</td>
      <Show when={!props.aram}><td class={`px-1.5 text-right ${extraColumn(props.scored)}`}>{line().visionScore}</td></Show>
      <td class={`py-2 pr-2.5 pl-3 ${extraColumn(props.scored)}`}>
        <span class="flex gap-0.5"><For each={line().items.slice(0, 7)}>{(id) => <ItemIcon id={id} size={16} radius={3} />}</For></span>
      </td>
    </tr>
  );
}

function TeamTable(props: {
  readonly rows: readonly Row[];
  readonly ally: boolean;
  readonly won: boolean | null;
  readonly maxDamage: number;
  readonly scored: boolean;
  readonly ranked: boolean;
  readonly aram: boolean;
}): JSX.Element {
  const head = "px-1.5 pb-2 text-right font-normal";
  return (
    <table class="w-full table-fixed text-[12px] tabular-nums text-base-content/80">
      <thead class="text-muted">
        <tr>
          <th class="pb-2 pl-2.5 text-left font-normal">
            <span class="flex items-baseline gap-3">
              <span class="text-[14px] text-base-content">{props.ally ? t("Ton équipe") : t("Adversaires")}</span>
              <Show when={props.won !== null}>
                <span class={props.won === true ? "text-success" : "text-error"}>{props.won === true ? t("Victoire") : t("Défaite")}</span>
              </Show>
            </span>
          </th>
          <Show when={props.scored}>
            <th class="w-[66px] px-1.5 pb-2 text-left font-normal">{t("Note")}</th>
            <th class="w-[168px] px-1.5 pb-2 text-left font-normal">{t("Pourquoi")}</th>
          </Show>
          <th class={`w-[74px] ${head}`}>KDA</th>
          <th class={`w-[38px] ${head}`}>CS</th>
          <th class="w-[98px] pr-2.5 pb-2 pl-1.5 text-right font-normal">{t("Dégâts")}</th>
          <th class={`w-[64px] ${head} ${extraColumn(props.scored)}`}>{t("Or")}</th>
          <Show when={!props.aram}><th class={`w-[56px] ${head} ${extraColumn(props.scored)}`}>{t("Vision")}</th></Show>
          <th class={`w-[148px] pb-2 pl-3 text-left font-normal ${extraColumn(props.scored)}`}>{t("Objets")}</th>
        </tr>
      </thead>
      <tbody>
        <For each={props.rows}>{(row) => <PlayerRow row={row} maxDamage={props.maxDamage} scored={props.scored} ranked={props.ranked} aram={props.aram} />}</For>
      </tbody>
    </table>
  );
}

export function Scoreboard(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const lines = (): readonly ScoreLine[] => props.debrief.record.timeline.scoreboard;
  const team = (ally: boolean): readonly Row[] =>
    lines().map((line, index) => ({ line, score: props.debrief.scores[index] ?? null })).filter((row) => row.line.ally === ally);
  const maxDamage = (): number => Math.max(0, ...lines().map((line) => line.damageToChampions));
  const won = (ally: boolean): boolean | null => {
    const outcome = props.debrief.record.outcome;
    return outcome === "unknown" ? null : (outcome === "win") === ally;
  };
  const ranked = (): boolean => lines().some((line) => line.rankRead || line.party !== null);
  const missing = (): string =>
    [missingScoreText(props.debrief), ranked() ? null : t("Rangs et groupes non lus pendant cette partie.")].filter((text) => text !== null).join(" ");
  return (
    <section class="@container space-y-5">
      <h3 class="sr-only">{t("Tableau de la partie")}</h3>
      <Show when={missing()}>{(text) => <p class="text-[14px] text-base-content/70">{text()}</p>}</Show>
      <For each={[true, false]}>
        {(ally) => (
          <TeamTable
            rows={team(ally)} ally={ally} won={won(ally)} maxDamage={maxDamage()}
            scored={props.debrief.scores.length > 0} ranked={ranked()} aram={isAram(props.debrief.record)}
          />
        )}
      </For>
    </section>
  );
}
