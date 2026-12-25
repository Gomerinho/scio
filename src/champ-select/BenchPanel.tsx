import { For, Show, type JSX } from "solid-js";

import { formatGamesExact, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { BenchPick } from "../shared/types";
import { activeModifiers, modifierTone, type Modifier } from "./AramModifiers";

const ROOMY_BENCH = 5;
const SHOWN_MODIFIERS = 2;

function pickSummary(pick: BenchPick, modifiers: readonly Modifier[]): string {
  const rate = pick.winRate === null ? [] : [`${formatWinRate(pick.winRate)} WR, ${formatGamesExact(pick.games)}`];
  const balance = modifiers.map((modifier) => `${t(modifier.label)} ${modifier.value}`);
  return [pick.isCurrent ? `${pick.championName}, ${t("ton champion")}` : pick.championName, ...rate, ...balance, ...pick.reasons].join("\n");
}

function BenchCell(props: { readonly pick: BenchPick; readonly dense: boolean }): JSX.Element {
  const modifiers = (): readonly Modifier[] => activeModifiers(props.pick.modifiers);
  const hidden = (): number => modifiers().length - SHOWN_MODIFIERS;
  return (
    <li
      class="flex min-w-0 items-center rounded-sm border" title={pickSummary(props.pick, modifiers())}
      classList={{ "border-base-content bg-base-300": props.pick.isCurrent, "border-transparent bg-panel": !props.pick.isCurrent, "gap-2 p-2 @min-[900px]:gap-3 @min-[900px]:px-3": !props.dense, "flex-col gap-1 p-1 text-center": props.dense }}
    >
      <GameIcon src={championIconUrl(props.pick.championName)} label={props.pick.championName} size={props.dense ? 28 : 36} round title="" />
      <div class="min-w-0 text-xs">
        <p class="truncate" classList={{ "text-sm": !props.dense, "tracking-tighter @min-[900px]:tracking-normal": props.dense }}>
          <Show when={props.pick.winRate} fallback={<b class="font-semibold">{props.pick.championName}</b>}>
            {(rate) => <><b class="font-semibold">{formatWinRate(rate())}</b> <span class="text-muted">WR</span></>}
          </Show>
        </p>
        <p class="flex min-h-4 whitespace-nowrap" classList={{ "flex-col": !props.dense, "justify-center gap-1": props.dense }}>
          <For each={modifiers().slice(0, SHOWN_MODIFIERS)}>
            {(modifier) => <span class={modifierTone(modifier)}>{props.dense ? modifier.value.replace(/\s%$/u, "") : `${t(modifier.label)} ${modifier.value}`}</span>}
          </For>
          <Show when={hidden() > 0 && !props.dense}><span class="text-muted">+{hidden()} {t(hidden() > 1 ? "autres" : "autre")}</span></Show>
        </p>
      </div>
    </li>
  );
}

export function Bench(props: { readonly bench: readonly BenchPick[] }): JSX.Element {
  const dense = (): boolean => props.bench.length > ROOMY_BENCH;
  return (
    <Show when={props.bench.length > 0}>
      <ul class="grid auto-cols-fr grid-flow-col" classList={{ "gap-2": !dense(), "gap-1": dense() }} aria-label={t("Ton banc")}>
        <For each={props.bench}>{(pick) => <BenchCell pick={pick} dense={dense()} />}</For>
      </ul>
    </Show>
  );
}
