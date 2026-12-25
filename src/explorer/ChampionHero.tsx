import { Show, type JSX } from "solid-js";

import { AramModifiers } from "../champ-select/AramModifiers";
import { formatGamesExact, formatRoleLabel, formatWinRate, formatWinRatio } from "../shared/format";
import { t } from "../shared/i18n";
import { findWinRate, type Memory } from "../shared/memory";
import { TierBadge } from "../shared/TierBadge";
import type { ExploreResult, WinRate } from "../shared/types";
import { Portrait, PortraitName } from "../shell/Portrait";
import type { ChampionsState } from "./champions-model";

function ordinal(rank: number): string {
  return rank === 1 ? "1er" : `${String(rank)}e`;
}

function Figures(props: { readonly result: ExploreResult; readonly scope: string; readonly personal: WinRate | null }): JSX.Element {
  return (
    <>
      <Show when={props.result.measured} fallback={<p class="mt-3">{t("Statistiques indisponibles, build générique")}</p>}>
        <p class="mt-3 text-lg">
          <b class="font-semibold">{formatWinRate(props.result.winRate)} WR</b>
          <Show when={props.result.games > 0}> {t("sur")} {formatGamesExact(props.result.games)}</Show>
        </p>
      </Show>
      <Show when={props.result.tier}>
        {(tier) => (
          <p class="mt-2 flex items-center gap-2">
            <TierBadge tier={tier()} size={20} />
            <span>
              {t("Tier")} {tier()} {props.scope}
              <Show when={props.result.tierRank}>{(rank) => <span class="text-muted">, {ordinal(rank())} {t("du classement")}</span>}</Show>
            </span>
          </p>
        )}
      </Show>
      <Show when={props.personal}>
        {(mine) => <p class="mt-1 text-muted">{t("Toi")} : {formatWinRatio(mine().wins, mine().games)} WR {t("sur")} {formatGamesExact(mine().games)}</p>}
      </Show>
      <AramModifiers modifiers={props.result.aramModifiers} class="mt-4" />
    </>
  );
}

export function ChampionPortrait(props: {
  readonly champion: string;
  readonly result: ExploreResult | undefined;
  readonly state: ChampionsState;
  readonly memory: Memory;
}): JSX.Element {
  const aram = (): boolean => props.state.mode() !== "rift";
  const personal = (): WinRate | null => (aram() ? null : findWinRate(props.memory.stats().rift.champions, props.champion));
  const reserved = (): string => {
    if (aram()) { return "min-h-[168px]"; }
    return personal() === null ? "min-h-[72px]" : "min-h-24";
  };
  return (
    <Portrait champion={props.champion}>
      {() => (
        <>
          <PortraitName name={props.champion} />
          <div class={reserved()}>
            <Show when={props.result}>
              {(result) => <Figures result={result()} scope={aram() ? t("ARAM") : formatRoleLabel(props.state.role())} personal={personal()} />}
            </Show>
          </div>
        </>
      )}
    </Portrait>
  );
}
