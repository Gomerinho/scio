import { createSignal, For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import { Triangle } from "../shared/Triangle";
import type { ResolvedCounter } from "../shared/types";
import { ChampionCombo, ComboHeading, ComboRow } from "./ChampionCombo";
import { counterList, findMatchup } from "./champions-model";

const HINT_FACES = 4;
const QUICK_FACES = 5;

export function DuelRate(props: { readonly entry: ResolvedCounter | null; readonly base: number }): JSX.Element {
  return (
    <Show when={props.entry}>
      {(entry) => {
        const above = (): boolean => entry().winRate >= props.base;
        return (
          <span class="inline-flex items-center gap-1 whitespace-nowrap" title={`${above() ? t("Au-dessus de la moyenne") : t("Sous la moyenne")} (${formatWinRate(props.base)} WR)`}>
            <Triangle up={above()} class={above() ? "text-info" : "text-error"} />
            <b class="font-semibold text-base-content">{formatWinRate(entry().winRate)}</b>
            <span class="font-normal text-muted">WR</span>
          </span>
        );
      }}
    </Show>
  );
}

export interface OpponentProps {
  readonly names: readonly string[];
  readonly recent: readonly string[];
  readonly matchups: readonly ResolvedCounter[];
  readonly base: number;
  readonly selected: string | null;
  readonly onPick: (name: string | null) => void;
}

function OpponentSearchIdle(props: { readonly opponent: OpponentProps; readonly pick: (name: string) => void }): JSX.Element {
  return (
    <>
      <Show when={props.opponent.recent.length > 0}>
        <ComboHeading label={t("Tes derniers vis-à-vis")} />
        <For each={props.opponent.recent.slice(0, HINT_FACES)}>
          {(name) => <ComboRow name={name} hint={() => <DuelRate entry={findMatchup(props.opponent.matchups, name)} base={props.opponent.base} />} onPick={props.pick} />}
        </For>
      </Show>
      <Show when={props.opponent.matchups.length > 0}>
        <ComboHeading label={t("Le contrent")} />
        <For each={counterList(props.opponent.matchups, "hard").slice(0, HINT_FACES)}>
          {(entry) => <ComboRow name={entry.championName} hint={() => <DuelRate entry={entry} base={props.opponent.base} />} onPick={props.pick} />}
        </For>
      </Show>
    </>
  );
}

function ChosenOpponent(props: { readonly name: string; readonly opponent: OpponentProps }): JSX.Element {
  return (
    <span class="flex items-center gap-2">
      <b class="font-semibold">{props.name}</b>
      <DuelRate entry={findMatchup(props.opponent.matchups, props.name)} base={props.opponent.base} />
      <button type="button" class="grid size-7 place-items-center rounded-sm text-muted hover:text-base-content" aria-label={t("Retirer l'adversaire")} title={t("Retirer l'adversaire")} onClick={() => { props.opponent.onPick(null); }}>
        <Icon name="close" size={16} />
      </button>
    </span>
  );
}

export function OpponentPicker(props: { readonly opponent: OpponentProps }): JSX.Element {
  const [searching, setSearching] = createSignal(false);
  return (
    <div class="flex h-9 items-center gap-3">
      <span class="text-muted">{t("Contre")}</span>
      <Show
        when={searching()}
        fallback={
          <>
            <Show when={props.opponent.selected}>{(name) => <ChosenOpponent name={name()} opponent={props.opponent} />}</Show>
            <span class="flex items-center gap-2">
              <For each={props.opponent.recent.slice(0, QUICK_FACES)}>
                {(name) => (
                  <button
                    type="button" class="rounded-full transition-opacity" aria-pressed={name === props.opponent.selected} title={name}
                    classList={{ "opacity-50 hover:opacity-100": name !== props.opponent.selected }}
                    onClick={() => { props.opponent.onPick(name === props.opponent.selected ? null : name); }}
                  >
                    <GameIcon src={championIconUrl(name)} label={name} size={32} round />
                  </button>
                )}
              </For>
              <button type="button" class="grid size-8 place-items-center rounded-full bg-panel text-muted hover:text-base-content" aria-label={t("Chercher un adversaire")} title={t("Chercher un adversaire")} onClick={() => { setSearching(true); }}>
                <Icon name="search" size={16} />
              </button>
            </span>
          </>
        }
      >
        <ChampionCombo
          names={props.opponent.names} placeholder={t("Contre qui ?")} ariaLabel={t("Chercher un adversaire")} align="left" autoFocus
          hint={(name) => <DuelRate entry={findMatchup(props.opponent.matchups, name)} base={props.opponent.base} />}
          idle={(pick) => <OpponentSearchIdle opponent={props.opponent} pick={pick} />}
          onPick={props.opponent.onPick} onDismiss={() => { setSearching(false); }}
        />
      </Show>
    </div>
  );
}
