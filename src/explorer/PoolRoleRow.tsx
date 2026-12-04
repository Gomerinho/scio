import { createSignal, For, Show, type JSX } from "solid-js";

import { formatRoleLabel, formatWinRatio } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, roleIconUrl } from "../shared/icons";
import { findWinRate } from "../shared/memory";
import type { StatGroup } from "../shared/memory-types";
import type { PoolRoleKey } from "../shared/types";
import { ChampionCombo } from "./ChampionCombo";

function PoolChip(props: { readonly name: string; readonly stats: StatGroup; readonly onRemove: () => void }): JSX.Element {
  return (
    <span class="flex h-9 items-center gap-2 rounded-full border border-line bg-panel pr-1 pl-1 text-[13px] font-semibold">
      <GameIcon src={championIconUrl(props.name)} label={props.name} size={26} round />
      {props.name}
      <Show when={findWinRate(props.stats.champions, props.name)}>
        {(rate) => <span class="text-xs font-medium text-muted tabular-nums">{formatWinRatio(rate().wins, rate().games)} · {rate().games}</span>}
      </Show>
      <button
        type="button"
        class="grid size-7 place-items-center rounded-full text-muted hover:bg-base-300 hover:text-error"
        aria-label={`${t("Retirer")} ${props.name}`}
        title={`${t("Retirer")} ${props.name}`}
        onClick={() => { props.onRemove(); }}
      >
        <Icon name="close" size={14} />
      </button>
    </span>
  );
}

export function RoleRow(props: {
  readonly role: PoolRoleKey;
  readonly champions: readonly string[];
  readonly names: readonly string[];
  readonly stats: StatGroup;
  readonly onAdd: (name: string) => void;
  readonly onRemove: (name: string) => void;
}): JSX.Element {
  const [adding, setAdding] = createSignal(false);
  const available = (): readonly string[] => props.names.filter((name) => !props.champions.includes(name));
  return (
    <div class="grid grid-cols-[110px_minmax(0,1fr)] items-start gap-3 border-t border-line py-3 first:border-t-0">
      <span class="flex h-9 items-center gap-2 text-[13px] font-semibold">
        <img src={roleIconUrl(props.role)} alt="" class="size-4 opacity-80" />
        {formatRoleLabel(props.role)}
      </span>
      <div class="flex flex-wrap items-center gap-2">
        <For each={props.champions}>{(name) => <PoolChip name={name} stats={props.stats} onRemove={() => { props.onRemove(name); }} />}</For>
        <Show
          when={adding()}
          fallback={
            <button
              type="button"
              class="flex h-9 items-center gap-1.5 rounded-full border border-dashed border-frame px-3 text-xs font-semibold text-base-content/70 hover:text-base-content"
              onClick={() => { setAdding(true); }}
            >
              <Icon name="plus" size={13} />
              {props.champions.length === 0 ? `${t("Ajouter un champion")} ${formatRoleLabel(props.role)}` : t("Ajouter")}
            </button>
          }
        >
          <ChampionCombo
            names={available()}
            placeholder={t("Nom du champion")}
            ariaLabel={`${t("Ajouter un champion")} ${formatRoleLabel(props.role)}`}
            align="left"
            autoFocus
            leading={() => <span class="w-1" />}
            hint={() => ""}
            idle={() => <p class="px-2 py-2 text-xs text-muted">{t("Tape le début d'un nom.")}</p>}
            onPick={props.onAdd}
            onDismiss={() => { setAdding(false); }}
          />
        </Show>
      </div>
    </div>
  );
}
