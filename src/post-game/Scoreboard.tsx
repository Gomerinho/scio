import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { ItemIcon } from "../shared/ItemIcon";
import { championIconUrl } from "../shared/icons";
import { t } from "../shared/i18n";
import type { MatchOutcome, ScoreLine } from "../shared/memory-types";

const NARROW_HIDDEN = "@max-[640px]:hidden";

function kilo(value: number): string {
  return `${(value / 1000).toFixed(1).replace(".", ",")} k`;
}

function sum(lines: readonly ScoreLine[], pick: (line: ScoreLine) => number): number {
  return lines.reduce((total, line) => total + pick(line), 0);
}

function PlayerRow(props: {
  readonly line: ScoreLine;
  readonly maxDamage: number;
  readonly opponent: boolean;
  readonly aram: boolean;
}): JSX.Element {
  const share = (): number => (props.maxDamage > 0 ? props.line.damageToChampions / props.maxDamage : 0);
  return (
    <tr
      class="border-t border-line"
      classList={{ "bg-base-200": props.line.local }}
    >
      <td class="border-l-2 py-1.5 pr-2 pl-2" classList={{ "border-l-base-content": props.line.local, "border-l-transparent": !props.line.local }}>
        <span class="flex min-w-0 items-center gap-2.5">
          <GameIcon src={championIconUrl(props.line.champion)} label={props.line.champion} size={26} round />
          <span class="min-w-0">
            <span class="block truncate text-[12.5px] font-semibold">{props.line.local ? t("Toi") : props.line.name}</span>
            <span class="block truncate text-[11px] text-muted">
              {props.line.champion} · niv. {props.line.level}
              <Show when={props.opponent}> · {t("vis-à-vis")}</Show>
            </span>
          </span>
        </span>
      </td>
      <td class="px-2 text-right tabular-nums">{`${String(props.line.kills)}/${String(props.line.deaths)}/${String(props.line.assists)}`}</td>
      <td class="px-2 text-right tabular-nums">{props.line.creepScore}</td>
      <td class="px-2">
        <span class="flex items-center gap-2">
          <span class="h-1 w-12 shrink-0 rounded-full bg-base-300">
            <span
              class="block h-full rounded-full"
              classList={{ "bg-base-content": props.line.local, "bg-base-content/40": !props.line.local }}
              style={{ width: `${String(Math.round(share() * 100))}%` }}
            />
          </span>
          <span class="ml-auto tabular-nums">{kilo(props.line.damageToChampions)}</span>
        </span>
      </td>
      <td class={`px-2 text-right tabular-nums ${NARROW_HIDDEN}`}>{kilo(props.line.gold)}</td>
      <td class="px-2 text-right tabular-nums">{props.aram ? "—" : props.line.visionScore}</td>
      <td class={`py-1.5 pr-2 pl-3 ${NARROW_HIDDEN}`}>
        <span class="flex gap-0.5">
          <For each={props.line.items.slice(0, 7)}>
            {(id) => <ItemIcon id={id} size={16} radius={3} />}
          </For>
        </span>
      </td>
    </tr>
  );
}

function TeamRows(props: {
  readonly lines: readonly ScoreLine[];
  readonly ally: boolean;
  readonly won: boolean | null;
  readonly maxDamage: number;
  readonly opponent: string | null;
  readonly aram: boolean;
}): JSX.Element {
  const result = (): string | null => {
    if (props.won === null) {
      return null;
    }
    return props.won ? t("Victoire") : t("Défaite");
  };
  return (
    <>
      <tr>
        <td colSpan={7} class="pt-4 pb-1.5 pl-0">
          <span class="flex items-baseline gap-2.5">
            <span class="scio-label" classList={{ "text-info": props.ally, "text-error": !props.ally }}>
              {props.ally ? t("Ton équipe") : t("Adversaires")}
            </span>
            <Show when={result()}>
              {(text) => (
                <span class="text-[11.5px] font-semibold" classList={{ "text-success": props.won === true, "text-error": props.won === false }}>
                  {text()}
                </span>
              )}
            </Show>
            <span class="text-[11.5px] tabular-nums text-muted">
              {sum(props.lines, (line) => line.kills)} kills · {kilo(sum(props.lines, (line) => line.gold))} or
            </span>
          </span>
        </td>
      </tr>
      <For each={props.lines}>
        {(line) => (
          <PlayerRow
            line={line}
            maxDamage={props.maxDamage}
            opponent={!props.ally && props.opponent !== null && line.champion === props.opponent}
            aram={props.aram}
          />
        )}
      </For>
    </>
  );
}

function flip(won: boolean | null): boolean | null {
  return won === null ? null : !won;
}

export function Scoreboard(props: {
  readonly lines: readonly ScoreLine[];
  readonly outcome: MatchOutcome;
  readonly opponent: string | null;
  readonly aram: boolean;
}): JSX.Element {
  const allies = (): readonly ScoreLine[] => props.lines.filter((line) => line.ally);
  const enemies = (): readonly ScoreLine[] => props.lines.filter((line) => !line.ally);
  const maxDamage = (): number => Math.max(0, ...props.lines.map((line) => line.damageToChampions));
  const won = (): boolean | null => (props.outcome === "unknown" ? null : props.outcome === "win");
  const head = "px-2 pb-1 text-right font-normal";

  return (
    <section class="@container">
      <h3 class="scio-label mb-1">{t("Tableau de la partie")}</h3>
      <table class="w-full text-[12.5px]">
        <thead class="scio-label">
          <tr>
            <th class="pb-1 pl-2 text-left font-normal">{t("Joueur")}</th>
            <th class={head}>KDA</th>
            <th class={head}>CS</th>
            <th class="px-2 pb-1 text-left font-normal">{t("Dégâts")}</th>
            <th class={`${head} ${NARROW_HIDDEN}`}>{t("Or")}</th>
            <th class={head}>{t("Vision")}</th>
            <th class={`pb-1 pl-3 text-left font-normal ${NARROW_HIDDEN}`}>{t("Objets")}</th>
          </tr>
        </thead>
        <tbody>
          <TeamRows lines={allies()} ally won={won()} maxDamage={maxDamage()} opponent={props.opponent} aram={props.aram} />
          <TeamRows
            lines={enemies()}
            ally={false}
            won={flip(won())}
            maxDamage={maxDamage()}
            opponent={props.opponent}
            aram={props.aram}
          />
        </tbody>
      </table>
    </section>
  );
}
