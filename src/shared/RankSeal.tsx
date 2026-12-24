import { Show, type JSX } from "solid-js";

import { formatWinRate } from "./format";
import { t } from "./i18n";
import { rankEmblemUrl } from "./icons";
import type { LadderTier, Rank, RankTier } from "./memory-types";

const ROMAN = ["", "I", "II", "III", "IV"] as const;
export const TIER_LABELS: Readonly<Record<LadderTier, string>> = {
  iron: "Fer", bronze: "Bronze", silver: "Argent", gold: "Or", platinum: "Platine", emerald: "Émeraude",
  diamond: "Diamant", master: "Maître", grandmaster: "Grand Maître", challenger: "Challenger",
};

export const RANK_TEXT: Readonly<Record<RankTier, string>> = {
  iron: "text-rank-iron", bronze: "text-rank-bronze", silver: "text-rank-silver", gold: "text-rank-gold",
  platinum: "text-rank-platinum", emerald: "text-rank-emerald", diamond: "text-rank-diamond",
};
const LADDER_TEXT: Readonly<Record<LadderTier, string>> = { ...RANK_TEXT, master: "text-base-content", grandmaster: "text-base-content", challenger: "text-base-content" };

export const rankTone = (rank: Rank | null): string => (rank === null ? "text-muted" : LADDER_TEXT[rank.tier]);

export function rankLabel(rank: Rank | null): string {
  if (rank === null) { return t("Non classé"); }
  const tier = t(TIER_LABELS[rank.tier]);
  return rank.division === null ? tier : `${tier} ${ROMAN[rank.division] ?? ""}`;
}

export function rankWinRate(rank: Rank): string {
  const games = rank.wins + rank.losses;
  return games === 0 ? "" : `, ${formatWinRate(rank.wins / games)} WR`;
}

const EMBLEM_ZOOM = 4.6;

export function RankSeal(props: { readonly rank: Rank | null; readonly size: number }): JSX.Element {
  const box = (): JSX.CSSProperties => ({ width: `${String(props.size)}px`, height: `${String(props.size)}px` });
  return (
    <Show
      when={props.rank}
      fallback={
        <svg viewBox="-10 -10 64 64" width={props.size} height={props.size} aria-hidden="true" class="shrink-0 text-muted">
          <path d="M22 2 39 12v20L22 42 5 32V12Z" fill="currentColor" fill-opacity="0.13" stroke="currentColor" stroke-width="2" />
        </svg>
      }
    >
      {(rank) => (
        <span class="relative shrink-0 overflow-hidden" style={box()} aria-hidden="true">
          <img
            src={rankEmblemUrl(rank().tier)} alt="" draggable={false}
            class="absolute top-1/2 left-1/2 max-w-none -translate-x-1/2 -translate-y-1/2"
            style={{ width: `${String(props.size * EMBLEM_ZOOM)}px` }}
          />
        </span>
      )}
    </Show>
  );
}

export function RiotIdText(props: { readonly riotId: string }): JSX.Element {
  const parts = (): readonly [string, string] => {
    const at = props.riotId.lastIndexOf("#");
    return at < 0 ? [props.riotId, ""] : [props.riotId.slice(0, at), props.riotId.slice(at)];
  };
  return <>{parts()[0]}<span class="text-muted">{parts()[1]}</span></>;
}
