import { For, Show, type JSX } from "solid-js";

import { formatEloLabel, formatGamesExact, formatRoleLabel, formatWinRate } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championSplashUrl, roleIconUrl } from "../shared/icons";
import type { AramBalanceModifiers, BenchPick, ChampSelectBundle, ChampSelectState, PoolRoleKey } from "../shared/types";
import { AramModifiers } from "./AramModifiers";
import { TeamStrip } from "./TeamStrip";

const RIFT_ROLES: readonly PoolRoleKey[] = ["top", "jungle", "mid", "bottom", "support"];
const ROLE_OPTIONS = RIFT_ROLES.map((role) => ({ value: role, label: formatRoleLabel(role) }));
const NAME_GLYPH_EM = 0.72;
const NAME_MAX_PX = 56;
const WAITING = "En attente";

interface MatchupStat {
  readonly label: string;
  readonly winRate: number;
  readonly caption: string;
}

function matchupStat(cs: ChampSelectState, bundle: ChampSelectBundle | null): MatchupStat | null {
  if (bundle === null) {
    return null;
  }
  const elo = formatEloLabel(bundle.meta.elo);
  const counter = bundle.counters.find((entry) => entry.championId === cs.localChampionId);
  if (counter !== undefined) {
    return { label: t("Victoire du matchup"), winRate: counter.winRate, caption: `${formatGamesExact(counter.games)} · ${elo}` };
  }
  const baseline = bundle.meta.baselineWinRate;
  return baseline > 0
    ? { label: `${t("Victoire de")} ${cs.localChampion}`, winRate: baseline, caption: elo }
    : null;
}

function nameSize(name: string): string {
  return `min(${String(NAME_MAX_PX)}px, calc(100cqw / ${String(Math.max(name.length, 1) * NAME_GLYPH_EM)}))`;
}

function Splash(props: { readonly champion: string; readonly side: "me" | "foe" }): JSX.Element {
  return (
    <Show when={championSplashUrl(props.champion)}>
      {(src) => (
        <div
          class="absolute inset-y-0 w-1/2 bg-no-repeat [mask-image:linear-gradient(90deg,#000_20%,transparent_92%)]"
          classList={{
            "left-0 opacity-60 [background-position:30%_22%]": props.side === "me",
            "right-0 -scale-x-100 opacity-50 [background-position:52%_24%]": props.side === "foe",
          }}
          style={{ "background-image": `url(${src()})`, "background-size": "720px auto" }}
        />
      )}
    </Show>
  );
}

function ChampionName(props: { readonly name: string }): JSX.Element {
  return (
    <p
      class="font-display leading-[1.25] font-bold tracking-[-0.05em] whitespace-nowrap [text-shadow:0_2px_24px_rgb(0_0_0/0.55)]"
      style={{ "font-size": nameSize(props.name) }}
    >
      {props.name}
    </p>
  );
}

function PillSelect(props: {
  readonly ariaLabel: string;
  readonly value: string;
  readonly options: readonly { readonly value: string; readonly label: string }[];
  readonly onChange: (value: string) => void;
  readonly children: () => JSX.Element;
}): JSX.Element {
  return (
    <label class="relative inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border border-line bg-base-200 px-2.5 text-xs font-semibold text-base-content/70 transition-colors has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-base-content hover:text-base-content">
      {props.children()}
      <select class="absolute inset-0 h-full w-full cursor-pointer opacity-0" aria-label={props.ariaLabel} onChange={(event) => { props.onChange(event.currentTarget.value); }}>
        <For each={props.options}>{(option) => <option value={option.value} selected={option.value === props.value}>{option.label}</option>}</For>
      </select>
    </label>
  );
}

function RolePill(props: {
  readonly role: PoolRoleKey | null;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  return (
    <PillSelect
      ariaLabel={t("Rôle")}
      value={props.role ?? ""}
      options={ROLE_OPTIONS}
      onChange={(value) => {
        const role = RIFT_ROLES.find((candidate) => candidate === value);
        if (role !== undefined) {
          props.onSelectRole(role);
        }
      }}
    >
      {() => (
        <>
          <Show when={props.role}>
            {(role) => <img src={roleIconUrl(role())} alt="" draggable={false} class="size-[15px]" />}
          </Show>
          <span>{props.role === null ? t("Rôle") : formatRoleLabel(props.role)}</span>
          <Icon name="chevronDown" size={12} />
        </>
      )}
    </PillSelect>
  );
}

function OpponentPill(props: {
  readonly cs: ChampSelectState;
  readonly opponent: string;
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  return (
    <PillSelect
      ariaLabel={t("Changer de vis-à-vis")}
      value={props.opponent}
      options={props.cs.enemies.map((pick) => ({ value: pick.champion, label: pick.champion }))}
      onChange={(champion) => {
        props.onSelectOpponent(champion === props.cs.detectedOpponent ? null : champion);
      }}
    >
      {() => (
        <>
          <Icon name="swap" size={12} />
          <span>{t("Changer")}</span>
        </>
      )}
    </PillSelect>
  );
}

function HeroCenter(props: { readonly stat: MatchupStat }): JSX.Element {
  const value = (): string => formatWinRate(props.stat.winRate).replace(/ %$/u, "");
  return (
    <div class="relative z-10 flex flex-col items-center gap-1.5 px-5 text-center">
      <span class="scio-label">{props.stat.label}</span>
      <span class="font-display text-5xl leading-none font-bold tracking-[-0.04em] tabular-nums">
        {value()}
        <small class="ml-[0.08em] text-5xl font-normal text-muted">%</small>
      </span>
      <span class="text-xs text-muted tabular-nums">{props.stat.caption}</span>
    </div>
  );
}

export function MatchupHero(props: {
  readonly cs: ChampSelectState;
  readonly bundle: ChampSelectBundle | null;
  readonly activeRole: PoolRoleKey | null;
  readonly opponent: string;
  readonly isAram: boolean;
  readonly bench: readonly BenchPick[];
  readonly aramModifiers: AramBalanceModifiers | null;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly onSelectRole: (role: PoolRoleKey) => void;
}): JSX.Element {
  const showOpponent = (): boolean => !props.isAram && props.opponent !== WAITING;
  return (
    <div class="scio-panel overflow-hidden">
      <div class="relative grid h-[124px] grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center px-7">
        <Splash champion={props.cs.localChampion} side="me" />
        <Show when={showOpponent()}>
          <Splash champion={props.opponent} side="foe" />
        </Show>
        <div class="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,rgb(17_19_23/0.55),rgb(17_19_23/0.2)_30%,rgb(17_19_23/0.2)_70%,rgb(17_19_23/0.55))]" />
        <div class="relative z-10 flex min-w-0 flex-col items-start gap-1.5 @container">
          <ChampionName name={props.cs.localChampion} />
          <Show when={!props.isAram}>
            <RolePill role={props.activeRole} onSelectRole={props.onSelectRole} />
          </Show>
        </div>
        <div class="col-start-2">
          <Show when={matchupStat(props.cs, props.bundle)}>{(stat) => <HeroCenter stat={stat()} />}</Show>
        </div>
        <Show when={!props.isAram} fallback={<AramModifiers modifiers={props.aramModifiers} />}>
          <div class="relative z-10 col-start-3 flex min-w-0 flex-col items-end gap-1.5 @container">
            <ChampionName name={props.opponent} />
            <div class="flex items-center gap-2.5">
              <span class="scio-label text-error">{t("Vis-à-vis")}</span>
              <OpponentPill cs={props.cs} opponent={props.opponent} onSelectOpponent={props.onSelectOpponent} />
            </div>
          </div>
        </Show>
      </div>
      <TeamStrip
        cs={props.cs}
        opponent={props.opponent}
        isAram={props.isAram}
        bench={props.bench}
        onSelectOpponent={props.onSelectOpponent}
      />
    </div>
  );
}
