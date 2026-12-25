import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGamesExact, formatRoleLabel, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import type { PoolRoleKey, PoolSuggestion, StatGroup } from "../shared/types";
import { ChampionCombo } from "./ChampionCombo";

const SLOT = "relative flex w-[72px] min-w-0 flex-col items-center text-xs";

function SlotFace(props: { readonly name: string; readonly record: { readonly wins: number; readonly games: number } | null }): JSX.Element {
  return (
    <>
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={48} round />
      <span class="mt-1 w-full truncate text-center font-semibold" title={props.name}>{props.name}</span>
      <Show when={props.record}>
        {(record) => <span class="text-muted" title={formatGamesExact(record().games)}>{formatWinRatio(record().wins, record().games)} WR</span>}
      </Show>
    </>
  );
}

export function PoolRoleCard(props: {
  readonly role: PoolRoleKey;
  readonly champions: readonly string[];
  readonly suggestions: readonly PoolSuggestion[];
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onAdd: (name: string) => void;
  readonly onRemove: (name: string) => void;
}): JSX.Element {
  const [adding, setAdding] = createSignal(false);
  const empty = (): boolean => props.champions.length + props.suggestions.length === 0;
  const addLabel = (): string => `${t("Ajouter un champion")} ${formatRoleLabel(props.role)}`;
  return (
    <section class="grid grid-cols-[96px_minmax(0,1fr)] gap-3 rounded-sm border border-line p-3" aria-label={formatRoleLabel(props.role)}>
      <h3 class="flex h-12 items-center gap-2 font-semibold">
        <img src={roleIconUrl(props.role)} alt="" class="size-4" />
        {formatRoleLabel(props.role)}
        <span class="font-normal text-muted tabular-nums">{props.champions.length}</span>
      </h3>
      <div class="flex flex-wrap gap-y-3">
        <For each={props.champions}>
          {(name) => (
            <div class={SLOT}>
              <SlotFace name={name} record={findWinRate(props.stats.champions, name)} />
              <button
                type="button" class="absolute -top-1 right-1 grid size-6 place-items-center rounded-full border border-frame bg-base-200 text-muted hover:text-error"
                aria-label={`${t("Retirer")} ${name}`} title={`${t("Retirer")} ${name}`} onClick={() => { props.onRemove(name); }}
              >
                <Icon name="close" size={12} />
              </button>
            </div>
          )}
        </For>
        <For each={props.suggestions}>
          {(entry) => (
            <button type="button" class={`${SLOT} group`} aria-label={`${t("Ajouter")} ${entry.champion} (${formatRoleLabel(entry.role)})`} onClick={() => { props.onAdd(entry.champion); }}>
              <span class="flex w-full flex-col items-center opacity-50 group-hover:opacity-100"><SlotFace name={entry.champion} record={entry} /></span>
              <span class="absolute -top-1 right-1 grid size-6 place-items-center rounded-full border border-dashed border-muted bg-base-200"><Icon name="plus" size={12} /></span>
            </button>
          )}
        </For>
        <Show
          when={adding()}
          fallback={
            <button
              type="button" class="flex h-12 items-center justify-center gap-2 border border-dashed border-frame text-muted hover:border-muted hover:text-base-content"
              classList={{ "w-full rounded-sm font-semibold": empty(), "mx-3 w-12 rounded-full": !empty() }}
              aria-label={addLabel()} title={addLabel()} onClick={() => { setAdding(true); }}
            >
              <Icon name="plus" size={16} />
              <Show when={empty()}>{t("Ajouter")}</Show>
            </button>
          }
        >
          <div class="flex h-12 w-full items-center">
            <ChampionCombo
              names={props.names.filter((name) => !props.champions.includes(name))} placeholder={t("Champion")} ariaLabel={addLabel()}
              align="left" autoFocus hint={() => ""} onPick={props.onAdd} onDismiss={() => { setAdding(false); }}
            />
          </div>
        </Show>
      </div>
    </section>
  );
}
