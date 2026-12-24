import { createSignal, For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { roleKey } from "../shared/icons";
import { InlineSelect } from "../shared/InlineSelect";
import { TIER_LABELS } from "../shared/RankSeal";
import { tipOn } from "../shared/tip";
import { Triangle } from "../shared/Triangle";
import type { EloBracket, LevelRank, MatchDebrief, Measure, PoolRoleKey, RankLevel, Verdict } from "../shared/types";

const RANK_FROM_ELO: Readonly<Record<EloBracket, LevelRank>> = { emeraldPlus: "emerald", gold: "gold", allRanks: "platinum" };
const ROLE_PLAYER: Readonly<Record<PoolRoleKey, string>> = {
  top: "d'un toplaner", jungle: "d'un jungler", mid: "d'un midlaner", bottom: "d'un tireur", support: "d'un support",
};
const percent = (permille: number): string => `${String(permille / 10)}%`;

let rememberedRank: LevelRank | null = null;

function Bullet(props: { readonly measure: Measure }): JSX.Element {
  const scale = (): Measure["scale"] => props.measure.scale;
  const bar = (): readonly [number, number] => [Math.min(scale().origin, scale().value), Math.max(scale().origin, scale().value)];
  return (
    <span class="relative block h-8" aria-hidden="true">
      <span class="absolute top-0 left-0 h-3.5 bg-panel" style={{ width: percent(scale().low) }} />
      <span class="absolute top-0 h-3.5 bg-base-300" style={{ left: percent(scale().low), width: percent(scale().high - scale().low) }} />
      <span class="absolute top-0 right-0 h-3.5 bg-base-content/30" style={{ left: percent(scale().high) }} />
      <span class="absolute top-1 h-1.5 min-w-0.5 bg-base-content" style={{ left: percent(bar()[0]), width: percent(bar()[1] - bar()[0]) }} />
      <span class="absolute -top-1 h-5.5 w-[3px] -translate-x-1/2 bg-base-content outline-2 outline-base-100" style={{ left: percent(scale().median) }} />
      <span class="absolute inset-x-0 bottom-0 flex justify-between text-xs leading-none text-muted">
        <For each={scale().ticks}>{(tick) => <span>{tick}</span>}</For>
      </span>
    </span>
  );
}

const VERDICTS: Readonly<Record<Verdict, readonly [string, string]>> = {
  below: ["text-warning", "en retard"], within: ["text-muted", ""], above: ["text-success", "solide"],
};

function VerdictLine(props: { readonly measure: Measure }): JSX.Element {
  const word = (): string => VERDICTS[props.measure.verdict][1];
  return (
    <span class="block text-xs whitespace-nowrap text-muted">
      <Show when={word()}>
        {(text) => (
          <span class={VERDICTS[props.measure.verdict][0]}>
            <Triangle up={props.measure.verdict === "above"} class="mr-1" />{t(text())},{" "}
          </span>
        )}
      </Show>
      {props.measure.reference}
    </span>
  );
}

function MeasureRow(props: { readonly measure: Measure; readonly advised: boolean }): JSX.Element {
  const tip = tipOn(() => <>{props.measure.detail}</>);
  return (
    <li class="grid grid-cols-[72px_minmax(0,1fr)_168px] items-center gap-x-4 py-3 @2xl:gap-x-6" {...tip}>
      <span class="font-semibold">{props.measure.label}</span>
      <Bullet measure={props.measure} />
      <span><b class="font-semibold">{props.measure.value}</b><VerdictLine measure={props.measure} /></span>
      <Show when={props.advised ? props.measure.advice : ""}>{(advice) => <p class="col-span-2 col-start-2 mt-1 max-w-[72ch] text-muted">{advice()}</p>}</Show>
    </li>
  );
}

export function LevelSection(props: { readonly debrief: MatchDebrief; readonly elo: EloBracket; readonly compact?: boolean }): JSX.Element {
  const [chosen, setChosen] = createSignal<LevelRank | null>(rememberedRank);
  const rank = (): LevelRank => chosen() ?? RANK_FROM_ELO[props.elo];
  const level = (): RankLevel | undefined => props.debrief.levels.find((entry) => entry.rank === rank());
  const ranked = (): boolean => level()?.measures.some((measure) => measure.kind === "kda") ?? false;
  const measures = (all: readonly Measure[]): readonly Measure[] => (props.compact === true ? all.filter((measure) => measure.verdict === "below") : all);
  const player = (): string => {
    const role = roleKey(props.debrief.record.role);
    return role === null ? t("d'un joueur") : t(ROLE_PLAYER[role]);
  };
  return (
    <Show when={(level()?.measures.length ?? 0) > 0 ? level() : undefined}>
      {(shown) => (
        <section class="@container">
          <h2 class="max-w-[30em] text-balance" classList={{ "text-title": props.compact !== true, "text-lg font-semibold": props.compact === true }}>{shown().title}</h2>
          <p class="mt-2 text-muted">
            <Show when={ranked()} fallback={t("Trait vertical : le repère, la moitié des kills et un cinquième des dégâts de l'équipe.")}>
              {t("Trait vertical : la médiane")} {player()}{" "}
              <InlineSelect
                label={t("Changer le rang de comparaison")} value={rank()} text={t(TIER_LABELS[rank()])}
                options={props.debrief.levels.map((entry) => ({ id: entry.rank, label: t(TIER_LABELS[entry.rank]) }))}
                onChange={(next) => { rememberedRank = next; setChosen(next); }}
              />
            </Show>
            {ranked() ? ". " : " "}{t("Bandes : en retard, dans la moyenne, solide.")}
          </p>
          <ul class="mt-4"><For each={measures(shown().measures)}>{(measure) => <MeasureRow measure={measure} advised={props.compact !== true} />}</For></ul>
        </section>
      )}
    </Show>
  );
}
