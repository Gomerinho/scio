import { For, Show, type JSX } from "solid-js";

import { formatEloLabel, formatGamesExact, formatRoleLabel, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl } from "../shared/icons";
import { InlineSelect } from "../shared/InlineSelect";
import type { ChampSelectBundle, ChampSelectState, DraftPick, PoolRoleKey, WinRate } from "../shared/types";
import { Portrait, PortraitName } from "../shell/Portrait";
import { Banner } from "../UpdateBanner";
import { AramModifiers } from "./AramModifiers";

const RIFT_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];
const WAITING = "En attente";
const ENEMY_SEATS = 5;
const ALLY_SEATS = 4;

function OpenSeats(props: { readonly seats: number; readonly taken: number }): JSX.Element {
  return <For each={Array.from({ length: Math.max(0, props.seats - props.taken) })}>{() => <span class="size-9 rounded-full bg-panel" />}</For>;
}

export function LaunchAlert(props: { readonly imminent: boolean; readonly checks: readonly string[] }): JSX.Element {
  return (
    <Show when={props.imminent && props.checks.length > 0}>
      <Banner tone="warning" icon="alert">{() => <span>{props.checks.join(" ")}</span>}</Banner>
    </Show>
  );
}

interface MatchupStat { readonly winRate: number; readonly caption: string }

function matchupStat(cs: ChampSelectState, bundle: ChampSelectBundle, opponent: string | null): MatchupStat | null {
  const elo = formatEloLabel(bundle.meta.elo);
  const counter = opponent === null ? undefined : bundle.counters.find((entry) => entry.championId === cs.localChampionId);
  if (counter !== undefined) {
    return { winRate: counter.winRate, caption: `${t("sur")} ${formatGamesExact(counter.games)}` };
  }
  const baseline = bundle.meta.baselineWinRate;
  return baseline > 0 ? { winRate: baseline, caption: `${t("en")} ${elo}` } : null;
}

function OwnRecord(props: { readonly record: WinRate; readonly opponent: string }): JSX.Element {
  const losses = (): number => props.record.games - props.record.wins;
  return (
    <p class="mt-1 text-muted">
      {t("Toi contre")} {props.opponent} : {props.record.wins} {t(props.record.wins > 1 ? "victoires" : "victoire")}, {losses()} {t(losses() > 1 ? "défaites" : "défaite")}
    </p>
  );
}

export function DraftPortrait(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle | null;
  readonly activeRole: PoolRoleKey | null;
  readonly opponent: string;
  readonly isAram: boolean;
  readonly record: WinRate | null;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  const foe = (): string | null => (props.isAram || props.opponent === WAITING ? null : props.opponent);
  return (
    <Portrait champion={props.cs.localChampion}>
      {() => (
        <>
          <PortraitName name={props.cs.localChampion} />
          <Show when={!props.isAram}>
            <p class="mt-3 text-lg">
              <InlineSelect
                label={t("Changer de rôle")} value={props.activeRole} text={props.activeRole === null ? t("Rôle") : formatRoleLabel(props.activeRole)}
                options={RIFT_ROLES.map((role) => ({ id: role, label: formatRoleLabel(role) }))} onChange={(role) => { props.onSelectRole(role); }}
              />
              <Show when={foe()}>{(name) => <> {t("contre")} {name()}</>}</Show>
            </p>
          </Show>
          <div classList={{ "min-h-7": !props.isAram, "min-h-[124px]": props.isAram }}>
            <Show when={props.bundle === null ? null : matchupStat(props.cs, props.bundle, foe())}>
              {(stat) => <p class="mt-2"><b class="font-semibold">{formatWinRate(stat().winRate)} WR</b> <span class="text-muted">{stat().caption}</span></p>}
            </Show>
            <Show when={props.record}>{(record) => <OwnRecord record={record()} opponent={props.opponent} />}</Show>
            <AramModifiers modifiers={props.isAram ? (props.bundle?.aramModifiers ?? null) : null} />
          </div>
        </>
      )}
    </Portrait>
  );
}

function Enemies(props: {
  readonly picks: readonly DraftPick[];
  readonly opponent: string;
  readonly detected: string;
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  return (
    <div class="flex items-center gap-2">
      <span class="mr-1 text-muted">{t("Contre")}</span>
      <For each={props.picks}>
        {(pick) => (
          <button
            type="button" class="flex items-center gap-2 rounded-full transition-opacity" classList={{ "opacity-50 hover:opacity-100": pick.champion !== props.opponent }}
            title={pick.champion} aria-label={`${t("Choisir")} ${pick.champion} ${t("comme vis-à-vis")}`} aria-pressed={pick.champion === props.opponent}
            onClick={() => { props.onSelectOpponent(pick.champion === props.detected ? null : pick.champion); }}
          >
            <GameIcon src={championIconUrl(pick.champion)} label={pick.champion} size={36} round />
            <Show when={pick.champion === props.opponent}><b class="mr-1 font-semibold">{pick.champion}</b></Show>
          </button>
        )}
      </For>
      <OpenSeats seats={ENEMY_SEATS} taken={props.picks.length} />
    </div>
  );
}

export function TeamsRow(props: {
  readonly cs: ChampSelectState;
  readonly opponent: string;
  readonly isAram: boolean;
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  const mates = (): readonly DraftPick[] => props.cs.allies.filter((pick) => !pick.isLocalPlayer);
  return (
    <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3">
      <Show when={!props.isAram}>
        <Enemies picks={props.cs.enemies} opponent={props.opponent} detected={props.cs.detectedOpponent} onSelectOpponent={props.onSelectOpponent} />
      </Show>
      <div class="flex items-center gap-2">
        <span class="mr-1 text-muted">{t("Avec")}</span>
        <For each={mates()}>{(pick) => <GameIcon src={championIconUrl(pick.champion)} label={pick.champion} size={36} round title={pick.champion} />}</For>
        <OpenSeats seats={ALLY_SEATS} taken={mates().length} />
      </div>
    </div>
  );
}
