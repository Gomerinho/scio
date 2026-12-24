import { For, Show, type JSX } from "solid-js";

import { formatGamesExact, formatModifierPercent, formatWinRate, plainList } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import type { BenchPick } from "../shared/types";

const ADVICE = "Conseil uniquement : l'échange reste à ta main dans le client.";

function modifiersText(pick: BenchPick): string {
  return `${t("Infligés")} ${formatModifierPercent(pick.modifiers.dmgDealt)}, ${t("subis")} ${formatModifierPercent(pick.modifiers.dmgTaken)}`;
}

export function PickRow(props: {
  readonly name: string;
  readonly mark: string | null;
  readonly details: readonly string[];
  readonly winRate: number | null;
  readonly games?: number;
}): JSX.Element {
  return (
    <li class="grid grid-cols-[48px_minmax(0,1fr)_auto] items-center gap-4">
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={48} round />
      <div class="min-w-0">
        <p class="truncate"><b class="font-semibold">{props.name}</b><Show when={props.mark}> <span class="text-muted">{props.mark}</span></Show></p>
        <For each={props.details}>{(detail) => <p class="text-xs text-muted">{plainList(detail)}</p>}</For>
      </div>
      <Show when={props.winRate}>
        {(rate) => (
          <p class="text-right whitespace-nowrap">
            <b class="font-semibold">{formatWinRate(rate())}</b> <span class="text-muted">WR</span>
            <Show when={props.games}>{(games) => <span class="block text-xs text-muted">{formatGamesExact(games())}</span>}</Show>
          </p>
        )}
      </Show>
    </li>
  );
}

function benchTitle(bench: readonly BenchPick[]): string {
  const best = bench.filter((pick) => pick.winRate !== null).toSorted((a, b) => (b.winRate ?? 0) - (a.winRate ?? 0))[0];
  if (best === undefined) { return t("Ton banc"); }
  return best.isCurrent ? `${t("Garde")} ${best.championName}, ${t("personne ne gagne plus sur le banc")}` : `${best.championName} ${t("gagne le plus sur ton banc")}`;
}

export function BenchDetails(props: { readonly bench: readonly BenchPick[] }): JSX.Element {
  return (
    <section class="@container">
      <h2 class="text-title">{benchTitle(props.bench)}</h2>
      <p class="mt-2 text-muted">{t(ADVICE)}</p>
      <ul class="mt-8 grid gap-x-12 gap-y-6 @min-[700px]:grid-cols-2">
        <For each={props.bench}>
          {(pick) => <PickRow name={pick.championName} mark={pick.isCurrent ? t("ton champion") : null} details={[modifiersText(pick), ...pick.reasons]} winRate={pick.winRate} games={pick.games} />}
        </For>
      </ul>
    </section>
  );
}
