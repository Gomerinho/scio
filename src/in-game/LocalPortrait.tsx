import { Index, Show, type JSX } from "solid-js";

import { formatMinuteSecond, formatModifierPercent, formatRoleLabel } from "../shared/format";
import { Gold } from "../shared/Gold";
import { t } from "../shared/i18n";
import { roleKey } from "../shared/icons";
import type { WinRate } from "../shared/memory-types";
import type { AramModifiersSnapshot, InGameState, MatchDecision, MayhemAugmentSnapshot, ObjectiveTimerSnapshot, PlayerSnapshot } from "../shared/types";
import { Portrait, PortraitName } from "../shell/Portrait";
import { LaneOpponent } from "./LaneOpponent";
import { joinNames } from "./names";

function levelLine(player: PlayerSnapshot): string {
  const role = roleKey(player.role);
  const level = `${t("Niveau")} ${String(player.level)}`;
  return role === null ? level : `${level}, ${formatRoleLabel(role)}`;
}

function StatRow(props: { readonly label: string; readonly value: () => JSX.Element }): JSX.Element {
  return (
    <div class="flex items-baseline justify-between gap-3">
      <dt class="min-w-0 text-muted">{props.label}</dt>
      <dd class="shrink-0 font-semibold tabular-nums">{props.value()}</dd>
    </div>
  );
}

const objectiveValue = (objective: ObjectiveTimerSnapshot): string =>
  objective.secondsUntilSpawn > 0 ? formatMinuteSecond(objective.secondsUntilSpawn) : objective.status;

function LiveStatus(props: { readonly game: InGameState; readonly decision: MatchDecision | null }): JSX.Element {
  return (
    <dl>
      <Index each={props.game.objectives}>{(objective) => <StatRow label={objective().name} value={() => objectiveValue(objective())} />}</Index>
      <Index each={props.game.activeTimers}>
        {(timer) => <StatRow label={`${timer().label} (${timer().favorsAlly ? t("pour vous") : t("pour eux")})`} value={() => formatMinuteSecond(timer().secondsRemaining)} />}
      </Index>
      <StatRow label={t("Écart d'équipement")} value={() => <Gold amount={props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff} role="diff" />} />
    </dl>
  );
}

function AramBalance(props: { readonly mods: AramModifiersSnapshot }): JSX.Element {
  const rows = (): readonly (readonly [string, string])[] => {
    const { dmgDealt, dmgTaken, healing, shielding, abilityHaste } = props.mods;
    const percents = ([["Dégâts infligés", dmgDealt], ["Dégâts subis", dmgTaken], ["Soins", healing], ["Boucliers", shielding]] as const)
      .filter(([, value]) => Math.round((value - 1) * 100) !== 0)
      .map(([label, value]) => [t(label), formatModifierPercent(value)] as const);
    return abilityHaste === 0 ? percents : [...percents, [t("Hâte"), `${abilityHaste > 0 ? "+" : "−"}${String(Math.abs(abilityHaste))}`]];
  };
  return (
    <Show when={rows().length > 0}>
      <section>
        <h2 class="font-semibold">{t("Ton champion en ARAM")}</h2>
        <dl><Index each={rows()}>{(row) => <StatRow label={row()[0]} value={() => row()[1]} />}</Index></dl>
      </section>
    </Show>
  );
}

export function LocalPortrait(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly matchups: readonly WinRate[];
  readonly pickedAugments: readonly MayhemAugmentSnapshot[];
  readonly overlayHidden: boolean;
}): JSX.Element {
  const local = (): PlayerSnapshot | undefined => props.game.players.find((player) => player.isLocalPlayer);
  return (
    <Portrait champion={props.game.activeChampion}>
      {() => (
        <>
          <PortraitName name={props.game.activeChampion} />
          <p class="mt-3 flex items-baseline justify-between gap-3 text-lg">
            <Show when={local()}>{(player) => <span>{levelLine(player())}</span>}</Show>
            <span class="ml-auto font-semibold tabular-nums">{formatMinuteSecond(props.game.gameTimeSec)}</span>
          </p>
          <div class="mt-4 space-y-4">
            <Show when={props.overlayHidden}><LiveStatus game={props.game} decision={props.decision} /></Show>
            <LaneOpponent game={props.game} decision={props.decision} matchups={props.matchups} />
            <Show when={props.pickedAugments.length > 0}>
              <section>
                <h2 class="font-semibold">{t("Tes augments")}</h2>
                <p class="text-muted">{joinNames(props.pickedAugments.map((augment) => augment.name))}</p>
              </section>
            </Show>
            <Show when={props.game.aramModifiers}>{(mods) => <AramBalance mods={mods()} />}</Show>
          </div>
        </>
      )}
    </Portrait>
  );
}
