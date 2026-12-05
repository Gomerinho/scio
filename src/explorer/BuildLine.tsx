import { For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { itemIconUrl, summonerIconById } from "../shared/icons";
import type { BuildPage, PageAlternative } from "../shared/meta-types";
import { summonerSpellName } from "../shared/runes";
import type { ResolvedItemRef, SkillKey } from "../shared/types";

const CORE_COUNT = 3;
const SITUATION_MAX = 3;

function ItemIcon(props: { readonly item: ResolvedItemRef; readonly size: number }): JSX.Element {
  return (
    <GameIcon src={itemIconUrl(props.item.id)} label={props.item.name} size={props.size} radius={8} title={props.item.name} class="ring-1 ring-frame" />
  );
}

function Step(props: { readonly label: string; readonly first?: boolean; readonly children: () => JSX.Element }): JSX.Element {
  return (
    <div class="flex min-w-0 flex-col gap-2" classList={{ "pr-[18px] max-[999px]:pr-3": props.first === true, "border-l border-line px-[18px] max-[999px]:px-3": props.first !== true }}>
      <span class="scio-label">{props.label}</span>
      {props.children()}
    </div>
  );
}

function situational(page: BuildPage): readonly PageAlternative[] {
  const unique = new Map(page.items.flatMap((slot) => slot.alternatives).map((alt) => [alt.item.id, alt] as const));
  return [...unique.values()].filter((alt) => alt.reason.length > 0).slice(0, SITUATION_MAX);
}

function Spells(props: { readonly spells: readonly [number, number]; readonly base: readonly [number, number] | null; readonly opponent: string | null }): JSX.Element {
  const changed = (id: number): boolean => props.opponent !== null && props.base !== null && !props.base.includes(id);
  return (
    <div class="flex gap-2">
      <For each={props.spells}>
        {(id) => (
          <GameIcon
            src={summonerIconById(id)}
            label={summonerSpellName(id)}
            size={24}
            radius={6}
            title={changed(id) ? `${summonerSpellName(id)} · ${t("changé contre")} ${props.opponent ?? ""}` : summonerSpellName(id)}
            class={changed(id) ? "ring-2 ring-base-content" : "ring-1 ring-frame"}
          />
        )}
      </For>
    </div>
  );
}

function CoreItems(props: { readonly page: BuildPage }): JSX.Element {
  const items = (): readonly ResolvedItemRef[] => [
    ...(props.page.boots === null ? [] : [props.page.boots.item]),
    ...props.page.items.slice(0, CORE_COUNT).map((slot) => slot.item),
  ];
  return (
    <div class="flex items-start gap-2">
      <For each={items()}>
        {(item) => (
          <div class="flex w-[68px] flex-col gap-1 text-[11px] leading-tight text-base-content/70">
            <ItemIcon item={item} size={40} />
            <span class="line-clamp-2" title={item.name}>{item.name}</span>
          </div>
        )}
      </For>
    </div>
  );
}

function SkillKeys(props: { readonly priority: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex items-center gap-1.5">
      <For each={props.priority}>
        {(key, idx) => (
          <>
            <Show when={idx() > 0}><Icon name="chevronRight" size={11} class="text-muted" /></Show>
            <b class="font-display text-[13px] font-bold">{key}</b>
          </>
        )}
      </For>
    </div>
  );
}

export function BuildLine(props: {
  readonly page: BuildPage;
  readonly baseSpells: readonly [number, number] | null;
  readonly opponent: string | null;
  readonly matchupBuild: boolean;
  readonly priority: readonly SkillKey[];
}): JSX.Element {
  const later = (): readonly ResolvedItemRef[] => props.page.items.slice(CORE_COUNT).map((slot) => slot.item);
  const situation = (): readonly PageAlternative[] => situational(props.page);
  return (
    <div class="flex flex-wrap items-start gap-y-3 px-6 pt-3.5 max-[999px]:px-[18px]">
      <Step label={t("Départ")} first>
        {() => (
          <>
            <div class="flex items-center gap-2">
              <For each={props.page.starterItems}>{(item) => <ItemIcon item={item} size={32} />}</For>
            </div>
            <Show when={props.page.summonerSpells}>
              {(spells) => <Spells spells={spells()} base={props.baseSpells} opponent={props.opponent} />}
            </Show>
          </>
        )}
      </Step>
      <Step label={t("Cœur")}>{() => <CoreItems page={props.page} />}</Step>
      <Show when={later().length > 0}>
        <Step label={t("Ensuite")}>
          {() => (
            <div class="flex flex-wrap gap-2">
              <For each={later()}>{(item) => <ItemIcon item={item} size={32} />}</For>
            </div>
          )}
        </Step>
      </Show>
      <Show when={situation().length > 0}>
        <Step label={props.opponent !== null && props.matchupBuild ? `${t("Contre")} ${props.opponent}` : t("Situation")}>
          {() => (
            <For each={situation()}>
              {(alt) => (
                <div class="flex items-center gap-2 text-xs whitespace-nowrap text-base-content/70" title={`${alt.item.name} — ${alt.reason}`}>
                  <ItemIcon item={alt.item} size={26} />
                  {alt.reason}
                </div>
              )}
            </For>
          )}
        </Step>
      </Show>
      <Show when={props.priority.length > 0}>
        <Step label={t("Priorité")}>{() => <SkillKeys priority={props.priority} />}</Step>
      </Show>
    </div>
  );
}
