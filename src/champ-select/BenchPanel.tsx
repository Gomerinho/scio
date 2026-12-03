import { For, Show, type JSX } from "solid-js";

import { formatGamesCount, formatModifierPercent, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { BenchPick } from "../shared/types";
import { tileClass } from "./tile";

const RING = "ring-[1.5px] ring-offset-2 ring-offset-panel ring-base-content";
const ADVICE = "Conseil uniquement : l'échange reste à ta main dans le client.";

function modifiersText(pick: BenchPick): string {
  return `${t("Infligés")} ${formatModifierPercent(pick.modifiers.dmgDealt)} · ${t("Subis")} ${formatModifierPercent(pick.modifiers.dmgTaken)}`;
}

function benchTitle(pick: BenchPick): string {
  return [pick.championName, modifiersText(pick), ...pick.reasons].join("\n");
}

function BenchEntry(props: { readonly pick: BenchPick }): JSX.Element {
  return (
    <div class="flex min-w-9 flex-col items-center gap-1" title={benchTitle(props.pick)}>
      <GameIcon
        src={championIconUrl(props.pick.championName)}
        label={props.pick.championName}
        size={30}
        radius={9}
        class={props.pick.isCurrent ? RING : ""}
      />
      <Show when={props.pick.winRate} fallback={<span class="h-3.5" />}>
        {(rate) => (
          <span class="text-[11px] leading-none text-base-content/70 tabular-nums">{formatWinRate(rate())}</span>
        )}
      </Show>
    </div>
  );
}

export function BenchStrip(props: { readonly bench: readonly BenchPick[] }): JSX.Element {
  return (
    <Show when={props.bench.length > 0}>
      <div class="ml-auto flex items-center gap-2.5" title={t(ADVICE)}>
        <span class="scio-label mr-1.5">{t("Banc")}</span>
        <For each={props.bench}>{(pick) => <BenchEntry pick={pick} />}</For>
      </div>
    </Show>
  );
}

function BenchRow(props: { readonly pick: BenchPick }): JSX.Element {
  return (
    <li class={`flex items-start gap-3 ${tileClass(props.pick.isCurrent)}`}>
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={38} round />
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="flex items-baseline gap-1.5">
          <span class="truncate text-sm font-semibold">{props.pick.championName}</span>
          <Show when={props.pick.isCurrent}>
            <span class="scio-label">{t("Actuel")}</span>
          </Show>
        </div>
        <p class="text-[11px] text-muted tabular-nums">
          {modifiersText(props.pick)}
          <Show when={props.pick.winRate !== null}>{` · ${formatGamesCount(props.pick.games)}`}</Show>
        </p>
        <For each={props.pick.reasons}>{(reason) => <p class="text-[11px] text-base-content/70">{reason}</p>}</For>
      </div>
      <Show when={props.pick.winRate}>
        {(rate) => (
          <span class="text-sm font-bold tabular-nums" classList={{ "text-success": rate() >= 0.5, "text-warning": rate() < 0.5 }}>
            {formatWinRate(rate())}
          </span>
        )}
      </Show>
    </li>
  );
}

export function BenchDetails(props: { readonly bench: readonly BenchPick[] }): JSX.Element {
  return (
    <Show when={props.bench.length > 0}>
      <div class="scio-panel space-y-3 p-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <span class="scio-label">{t("Banc ARAM")}</span>
          <span class="text-[11px] text-muted">{t(ADVICE)}</span>
        </div>
        <ul class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <For each={props.bench}>{(pick) => <BenchRow pick={pick} />}</For>
        </ul>
      </div>
    </Show>
  );
}
