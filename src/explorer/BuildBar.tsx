import { createSignal, For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import type { BuildPage, ResolvedCounter } from "../shared/meta-types";
import { ChampionCombo, ComboHeading, ComboRow } from "./ChampionCombo";
import { counterList, findMatchup, pageLabel } from "./champions-model";

const HINT_FACES = 4;

export function DuelRate(props: { readonly entry: ResolvedCounter | null; readonly base: number; readonly class?: string }): JSX.Element {
  return (
    <Show when={props.entry}>
      {(entry) => (
        <span
          class={`font-bold tabular-nums ${props.class ?? ""}`}
          classList={{ "text-error": entry().winRate < props.base, "text-success": entry().winRate >= props.base }}
        >
          {formatWinRate(entry().winRate)}
        </span>
      )}
    </Show>
  );
}

function BuildTypes(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly recommendedId: string | null;
  readonly onSelect: (id: string) => void;
}): JSX.Element {
  return (
    <div role="tablist" aria-label={t("Type de build")} class="inline-flex max-w-full shrink-0 gap-0.5 rounded-full border border-line bg-panel p-[3px]">
      <For each={props.pages}>
        {(page) => (
          <button
            type="button"
            role="tab"
            aria-selected={page.id === props.activeId}
            class="inline-flex h-8 items-center gap-1.5 rounded-full px-3.5 text-sm font-semibold whitespace-nowrap transition-colors"
            classList={{
              "bg-base-300 text-base-content ring-1 ring-frame ring-inset": page.id === props.activeId,
              "text-muted hover:text-base-content": page.id !== props.activeId,
            }}
            title={page.name}
            onClick={() => { props.onSelect(page.id); }}
          >
            {pageLabel(page.name)}
            <Show when={page.games > 0}>
              <span class="text-xs font-medium text-muted tabular-nums">{formatWinRate(page.winRate)}</span>
            </Show>
            <Show when={page.id === props.recommendedId}>
              <span class="inline-flex items-center gap-[3px] text-[11px] text-success">
                <Icon name="check" size={12} />
                {t("conseillé")}
              </span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}

export interface OpponentProps {
  readonly names: readonly string[];
  readonly quick: readonly string[];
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

function QuickFaces(props: { readonly opponent: OpponentProps; readonly onSearch: () => void }): JSX.Element {
  return (
    <div class="flex items-center gap-1.5">
      <For each={props.opponent.quick}>
        {(name) => (
          <button
            type="button"
            class="rounded-full transition-opacity"
            classList={{
              "opacity-100 ring-2 ring-base-content ring-offset-2 ring-offset-base-100": name === props.opponent.selected,
              "opacity-55 hover:opacity-100": name !== props.opponent.selected,
            }}
            aria-pressed={name === props.opponent.selected}
            title={name}
            onClick={() => { props.opponent.onPick(name === props.opponent.selected ? null : name); }}
          >
            <GameIcon src={championIconUrl(name)} label={name} size={30} round class="max-[999px]:size-[26px]!" />
          </button>
        )}
      </For>
      <button
        type="button"
        class="grid size-[30px] place-items-center rounded-full border border-dashed border-frame text-muted hover:text-base-content"
        aria-label={t("Chercher un adversaire")}
        title={t("Chercher un adversaire")}
        onClick={() => { props.onSearch(); }}
      >
        <Icon name="search" size={13} />
      </button>
    </div>
  );
}

function OpponentPicker(props: { readonly opponent: OpponentProps }): JSX.Element {
  const [searching, setSearching] = createSignal(false);
  return (
    <Show
      when={searching()}
      fallback={
        <>
          <QuickFaces opponent={props.opponent} onSearch={() => { setSearching(true); }} />
          <Show when={props.opponent.selected}>
            {(name) => (
              <span class="flex items-center gap-2 text-sm font-semibold whitespace-nowrap">
                {name()}
                <DuelRate entry={findMatchup(props.opponent.matchups, name())} base={props.opponent.base} class="text-[12.5px]" />
                <button
                  type="button"
                  class="grid size-7 place-items-center rounded-lg text-muted hover:bg-base-300 hover:text-base-content"
                  aria-label={t("Retirer l'adversaire")}
                  title={t("Retirer l'adversaire")}
                  onClick={() => { props.opponent.onPick(null); }}
                >
                  <Icon name="close" size={14} />
                </button>
              </span>
            )}
          </Show>
        </>
      }
    >
      <ChampionCombo
        names={props.opponent.names}
        placeholder={t("Contre qui ?")}
        ariaLabel={t("Chercher un adversaire")}
        align="right"
        autoFocus
        leading={() => <span class="w-1" />}
        hint={(name) => <DuelRate entry={findMatchup(props.opponent.matchups, name)} base={props.opponent.base} />}
        idle={(pick) => <OpponentSearchIdle opponent={props.opponent} pick={pick} />}
        onPick={props.opponent.onPick}
        onDismiss={() => { setSearching(false); }}
      />
    </Show>
  );
}

export function BuildBar(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | null;
  readonly recommendedId: string | null;
  readonly opponent: OpponentProps | null;
  readonly onSelectPage: (id: string) => void;
}): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-3 px-6 pt-3.5 max-[999px]:pt-3 max-[999px]:px-[18px]">
      <span class="scio-label">{t("Build")}</span>
      <BuildTypes pages={props.pages} activeId={props.activeId} recommendedId={props.recommendedId} onSelect={props.onSelectPage} />
      <Show when={props.opponent}>
        {(opponent) => (
          <span class="ml-auto flex items-center gap-3">
            <span class="scio-label">{t("Contre")}</span>
            <OpponentPicker opponent={opponent()} />
          </span>
        )}
      </Show>
    </div>
  );
}
