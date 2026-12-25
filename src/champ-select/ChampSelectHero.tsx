import { For, Show, type JSX } from "solid-js";

import { formatEloLabel, formatGamesExact, formatRoleLabel, formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { championIconUrl, championSplashUrl } from "../shared/icons";
import { InlineSelect } from "../shared/InlineSelect";
import type { ChampSelectBundle, ChampSelectState, DraftPick, PoolRoleKey, WinRate } from "../shared/types";
import { Banner } from "../UpdateBanner";
import { AramModifiers } from "./AramModifiers";

const RIFT_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];
const WAITING = "En attente";
const ENEMY_SEATS = 5;
const ALLY_SEATS = 4;

export function LaunchAlert(props: { readonly imminent: boolean; readonly checks: readonly string[] }): JSX.Element {
  return (
    <Show when={props.imminent && props.checks.length > 0}>
      <Banner tone="warning" icon="alert">{() => <span>{props.checks.join(" ")}</span>}</Banner>
    </Show>
  );
}

interface MatchupStat { readonly winRate: number; readonly caption: string }

function matchupStat(cs: ChampSelectState, bundle: ChampSelectBundle, opponent: string | null, isAram: boolean): MatchupStat | null {
  const counter = opponent === null ? undefined : bundle.counters.find((entry) => entry.championId === cs.localChampionId);
  if (counter !== undefined) {
    return { winRate: counter.winRate, caption: `${t("sur")} ${formatGamesExact(counter.games)}` };
  }
  const { baselineWinRate, elo, source } = bundle.meta;
  if (source === "localPreset" || baselineWinRate <= 0) { return null; }
  return { winRate: baselineWinRate, caption: `${t("en")} ${isAram ? "ARAM" : formatEloLabel(elo)}` };
}

function ownRecord(record: WinRate, opponent: string): string {
  const losses = record.games - record.wins;
  return `${t("Toi contre")} ${opponent} : ${String(record.wins)} ${t(record.wins > 1 ? "victoires" : "victoire")}, ${String(losses)} ${t(losses > 1 ? "défaites" : "défaite")}`;
}

function OpenSeats(props: { readonly seats: number; readonly taken: number; readonly size: string }): JSX.Element {
  return <For each={Array.from({ length: Math.max(0, props.seats - props.taken) })}>{() => <span class={`rounded-full bg-base-300 ${props.size}`} />}</For>;
}

function Enemies(props: {
  readonly picks: readonly DraftPick[];
  readonly opponent: string;
  readonly detected: string;
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  return (
    <div>
      <p class="mb-2 text-xs text-muted">{t("Ton vis-à-vis")}</p>
      <div class="flex items-center gap-3">
        <For each={props.picks}>
          {(pick) => (
            <button
              type="button" class="grid rounded-full outline-offset-2"
              classList={{ "outline-2 outline-base-content": pick.champion === props.opponent, "hover:outline-2 hover:outline-muted": pick.champion !== props.opponent }}
              title={pick.champion} aria-label={`${t("Choisir")} ${pick.champion} ${t("comme vis-à-vis")}`} aria-pressed={pick.champion === props.opponent}
              onClick={() => { props.onSelectOpponent(pick.champion === props.detected ? null : pick.champion); }}
            >
              <GameIcon src={championIconUrl(pick.champion)} label={pick.champion} size={36} round />
            </button>
          )}
        </For>
        <OpenSeats seats={ENEMY_SEATS} taken={props.picks.length} size="size-9" />
      </div>
    </div>
  );
}

function Allies(props: { readonly picks: readonly DraftPick[] }): JSX.Element {
  const mates = (): readonly DraftPick[] => props.picks.filter((pick) => !pick.isLocalPlayer);
  return (
    <div>
      <p class="mb-2 text-xs text-muted">{t("Avec")}</p>
      <div class="flex h-9 items-center gap-1">
        <For each={mates()}>{(pick) => <GameIcon src={championIconUrl(pick.champion)} label={pick.champion} size={28} round title={pick.champion} />}</For>
        <OpenSeats seats={ALLY_SEATS} taken={mates().length} size="size-7" />
      </div>
    </div>
  );
}

export function DraftHeader(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle | null;
  readonly activeRole: PoolRoleKey | null;
  readonly opponent: string;
  readonly isAram: boolean;
  readonly record: WinRate | null;
  readonly onSelectRole: (role: PoolRoleKey) => void;
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  const foe = (): string | null => (props.isAram || props.opponent === WAITING ? null : props.opponent);
  const stat = (): MatchupStat | null => (props.bundle === null ? null : matchupStat(props.cs, props.bundle, foe(), props.isAram));
  const art = (): string | null => (props.cs.localChampionId > 0 ? championSplashUrl(props.cs.localChampion) : null);
  return (
    <header class="relative flex h-20 items-center gap-6 overflow-hidden rounded-sm bg-panel pr-4 @min-[900px]:h-24">
      <div class="relative h-full w-40 shrink-0 @min-[900px]:w-52">
        <Show when={art()}>
          {(src) => (
            <img
              src={src()} alt="" draggable={false}
              class="absolute top-0 left-0 h-full w-[136%] max-w-none object-cover object-[50%_18%] [mask-image:linear-gradient(90deg,black_60%,transparent)]"
            />
          )}
        </Show>
      </div>
      <div class="relative min-w-0 flex-1">
        <p class="truncate font-display text-title leading-tight font-bold">{props.cs.localChampion}</p>
        <p class="truncate leading-tight">
          <Show when={!props.isAram}>
            <InlineSelect
              label={t("Changer de rôle")} value={props.activeRole} text={props.activeRole === null ? t("Rôle") : formatRoleLabel(props.activeRole)}
              options={RIFT_ROLES.map((role) => ({ id: role, label: formatRoleLabel(role) }))} onChange={(role) => { props.onSelectRole(role); }}
            />
            <Show when={foe()}>{(name) => <> {t("contre")} {name()}</>}</Show>
          </Show>
        </p>
        <p class="truncate text-xs text-muted" title={props.record === null ? undefined : ownRecord(props.record, props.opponent)}>
          <Show when={stat()}>{(entry) => <><b class="text-sm font-semibold text-base-content">{formatWinRate(entry().winRate)} WR</b> {entry().caption}</>}</Show>
          <Show when={props.record}>{(record) => <span class="hidden @min-[900px]:inline">. {ownRecord(record(), props.opponent)}</span>}</Show>
        </p>
      </div>
      <Show when={props.isAram} fallback={<Enemies picks={props.cs.enemies} opponent={props.opponent} detected={props.cs.detectedOpponent} onSelectOpponent={props.onSelectOpponent} />}>
        <AramModifiers modifiers={props.bundle?.aramModifiers ?? null} class="max-w-64 justify-end" />
      </Show>
      <Allies picks={props.cs.allies} />
    </header>
  );
}
