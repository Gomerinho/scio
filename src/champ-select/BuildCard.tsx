import { For, Show, type JSX } from "solid-js";

import { activePage, formatGamesCount, formatWinRate, isLowSample } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import { summonerSpellName } from "../shared/runes";
import type { BuildPage, ChampSelectBundle, FlashKey, PageAlternative, PageSlot, ResolvedItemRef, SkillKey } from "../shared/types";

const CORE_COUNT = 3;
const SITUATION_MAX = 4;
const FLASH_ID = 4;

const alternativesTitle = (slot: PageSlot): string =>
  [slot.item.name, ...slot.alternatives.map((alt) => `${alt.item.name} — ${alt.reason}`)].join("\n");

function Gold(props: { readonly amount: number }): JSX.Element {
  return <Show when={props.amount > 0}><span class="text-[13px] font-semibold text-gold tabular-nums">{props.amount.toLocaleString("fr-FR")}</span></Show>;
}

function BuildRow(props: { readonly label: string; readonly children: () => JSX.Element }): JSX.Element {
  return <div class="grid grid-cols-[104px_minmax(0,1fr)] items-center"><span class="scio-label">{props.label}</span>{props.children()}</div>;
}

export function WhyLine(props: { readonly text: string }): JSX.Element {
  const split = (): number => props.text.indexOf(" : ");
  return (
    <p class="px-4 pt-2.5 text-xs leading-relaxed text-base-content/70">
      <Show when={split() >= 0} fallback={<span class="font-semibold text-signal">{props.text}</span>}>
        <b class="font-semibold text-signal">{props.text.slice(0, split())}</b>
        {` : ${props.text.slice(split() + 3)}`}
      </Show>
    </p>
  );
}

function SpellKeys(props: { readonly spells: readonly [number, number]; readonly flashKey: FlashKey; readonly onSetFlashKey: (key: FlashKey) => void }): JSX.Element {
  const otherKey = (): FlashKey => (props.flashKey === "d" ? "f" : "d");
  const swapLabel = (): string => `${t("Saut éclair sur")} ${otherKey().toUpperCase()}`;
  return (
    <div class="flex items-center gap-2.5">
      <For each={props.spells}>
        {(id, idx) => (
          <span class="relative">
            <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={34} radius={8} title={summonerSpellName(id)} class="ring-1 ring-frame" />
            <kbd class="scio-kbd absolute -right-1.5 -bottom-[5px] min-w-[17px] justify-center bg-panel">{idx() === 0 ? "D" : "F"}</kbd>
          </span>
        )}
      </For>
      <Show when={props.spells.includes(FLASH_ID)}>
        <button type="button" class="grid size-7 place-items-center rounded-md border border-line text-muted transition-colors hover:text-base-content" aria-label={swapLabel()} title={swapLabel()} onClick={() => { props.onSetFlashKey(otherKey()); }}>
          <Icon name="swap" size={14} />
        </button>
      </Show>
    </div>
  );
}

function StarterLine(props: {
  readonly starters: readonly ResolvedItemRef[];
  readonly boots: ResolvedItemRef | null;
  readonly spells: readonly [number, number] | null;
  readonly flashKey: FlashKey;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const sep = <span class="mx-1.5 h-[30px] w-px bg-frame" />;
  const startersGold = (): number => props.starters.reduce((sum, item) => sum + item.totalGold, 0);
  return (
    <div class="flex min-w-0 flex-wrap items-center gap-y-2">
      <Show when={props.starters.length > 0}>
        <div class="flex items-center gap-2">
          <For each={props.starters}>{(item) => <ItemIcon id={item.id} name={item.name} size={34} radius={8} class="ring-1 ring-frame" />}</For>
          <Gold amount={startersGold()} />
        </div>
      </Show>
      <Show when={props.boots}>
        {(boots) => (
          <>
            <Show when={props.starters.length > 0}>{sep}</Show>
            <div class="flex items-center gap-2">
              <span class="scio-label mr-1">{t("Bottes")}</span>
              <ItemIcon id={boots().id} name={boots().name} size={34} radius={8} class="ring-1 ring-frame" />
              <Gold amount={boots().totalGold} />
            </div>
          </>
        )}
      </Show>
      <Show when={props.spells}>
        {(spells) => (
          <>
            <Show when={props.starters.length > 0 || props.boots !== null}>{sep}</Show>
            <div class="flex items-center gap-2">
              <span class="scio-label mr-1">{t("Sorts")}</span>
              <SpellKeys spells={spells()} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

function CoreRow(props: { readonly slots: readonly PageSlot[] }): JSX.Element {
  return (
    <div class="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2">
      <For each={props.slots}>
        {(slot, idx) => (
          <>
            <Show when={idx() > 0}><Icon name="chevronRight" size={14} class="text-muted" /></Show>
            <div class="relative flex min-w-0 items-center gap-[9px]" title={alternativesTitle(slot)}>
              <ItemIcon id={slot.item.id} name={slot.item.name} size={38} radius={8} class="ring-1 ring-frame" />
              <Show when={slot.alternatives.length > 0}>
                <span class="absolute top-[25px] left-[23px] grid h-[17px] place-items-center rounded-md border border-frame bg-base-100 px-[5px] text-[10px] font-bold text-base-content/70">+{slot.alternatives.length}</span>
              </Show>
              <div class="min-w-0">
                <p class="line-clamp-2 text-xs leading-tight font-semibold">{slot.item.name}</p>
                <Gold amount={slot.item.totalGold} />
              </div>
            </div>
          </>
        )}
      </For>
    </div>
  );
}

function SkillRow(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-x-5 gap-y-2">
      <div class="flex items-center gap-1">
        <For each={props.priority}>
          {(key, idx) => (
            <>
              <Show when={idx() > 0}><Icon name="chevronRight" size={12} class="text-muted" /></Show>
              <b class="grid size-[26px] place-items-center rounded-[7px] border text-[13px] font-bold" classList={{ "border-transparent bg-base-content text-base-100": idx() === 0, "border-frame bg-base-300": idx() > 0 }}>{key}</b>
            </>
          )}
        </For>
      </div>
      <Show when={props.order.length > 0}>
        <div class="flex items-center gap-1.5" title={props.order.join(" ")}>
          <span class="text-[11px] text-muted">{t("Niv. 1–3")}</span>
          <For each={props.order.slice(0, 3)}>{(key) => <b class="grid size-[22px] place-items-center rounded-[6px] border border-line bg-base-200 text-xs font-bold">{key}</b>}</For>
        </div>
      </Show>
    </div>
  );
}

function pageTitle(page: BuildPage): string {
  if (page.games <= 0) { return t("Preset local"); }
  return `${formatGamesCount(page.games)}${isLowSample(page.games) ? ` · ${t("Échantillon faible")}` : ""}`;
}

function insightLine(page: BuildPage): string | null {
  const { style, pros, cons } = page.insight;
  const reasons = [...pros.slice(0, 2), ...cons.slice(0, 1).map((con) => `${t("mais")} ${con.charAt(0).toLowerCase()}${con.slice(1)}`)];
  if (style === "") { return reasons.length === 0 ? null : reasons.join(" · "); }
  return reasons.length === 0 ? style : `${style} : ${reasons.join(" · ")}`;
}

function situationalAlternatives(page: BuildPage): readonly PageAlternative[] {
  const unique = new Map(page.items.flatMap((slot) => slot.alternatives).map((alt) => [alt.item.id, alt] as const));
  return [...unique.values()].filter((alt) => alt.reason.length > 0).slice(0, SITUATION_MAX);
}

function PageRows(props: {
  readonly page: BuildPage;
  readonly bundle: ChampSelectBundle;
  readonly flashKey: FlashKey;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const starters = (): readonly ResolvedItemRef[] => (props.page.starterItems.length > 0 ? props.page.starterItems : props.bundle.starterItems);
  const spells = (): readonly [number, number] | null => props.page.summonerSpells ?? props.bundle.meta.summonerSpells;
  const situation = (): readonly PageAlternative[] => situationalAlternatives(props.page);
  const later = (): BuildPage["items"] => props.page.items.slice(CORE_COUNT);
  const meta = (): ChampSelectBundle["meta"] => props.bundle.meta;
  return (
    <div class="grid gap-2.5 px-4 pt-2.5">
      <BuildRow label={t("Départ")}>
        {() => <StarterLine starters={starters()} boots={props.page.boots?.item ?? null} spells={spells()} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />}
      </BuildRow>
      <Show when={props.page.items.length > 0}>
        <BuildRow label={t("Cœur")}>{() => <CoreRow slots={props.page.items.slice(0, CORE_COUNT)} />}</BuildRow>
      </Show>
      <Show when={later().length > 0}>
        <BuildRow label={t("Ensuite")}>
          {() => (
            <div class="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1.5">
              <For each={later()}>
                {(slot) => (
                  <div class="flex min-w-0 items-center gap-2" title={alternativesTitle(slot)}>
                    <ItemIcon id={slot.item.id} name={slot.item.name} size={30} radius={8} class="ring-1 ring-frame" />
                    <span class="truncate text-xs font-semibold">{slot.item.name}</span>
                    <Gold amount={slot.item.totalGold} />
                  </div>
                )}
              </For>
            </div>
          )}
        </BuildRow>
      </Show>
      <Show when={situation().length > 0}>
        <BuildRow label={t("Situation")}>
          {() => (
            <div class="grid grid-cols-2 gap-x-5">
              <For each={situation()}>
                {(alt, idx) => (
                  <div class="flex min-w-0 items-center gap-2.5 py-1" classList={{ "border-b border-line": idx() < 2 && situation().length > 2 }}>
                    <ItemIcon id={alt.item.id} name={alt.item.name} size={30} radius={8} class="ring-1 ring-frame" />
                    <div class="min-w-0">
                      <p class="truncate text-sm leading-tight font-semibold">{alt.item.name}</p>
                      <p class="truncate text-xs text-muted">{alt.reason}</p>
                    </div>
                  </div>
                )}
              </For>
            </div>
          )}
        </BuildRow>
      </Show>
      <Show when={meta().skillPriority.length > 0}>
        <BuildRow label={t("Priorité")}>{() => <SkillRow priority={meta().skillPriority} order={meta().skillOrder.slice(0, 18)} />}</BuildRow>
      </Show>
    </div>
  );
}

export function BuildCard(props: {
  readonly bundle: ChampSelectBundle;
  readonly choicePageId: string | null;
  readonly flashKey: FlashKey;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const page = (): BuildPage | null => activePage(props.bundle.buildPages, props.choicePageId);
  return (
    <div class="scio-panel min-w-0 pb-3.5">
      <div class="flex flex-wrap items-center gap-1.5 px-4 pt-3.5">
        <span class="scio-label mr-0.5 text-base-content/70">{t("Build")}</span>
        <For each={props.bundle.buildPages}>
          {(candidate) => (
            <button
              type="button"
              class="inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-semibold transition-colors"
              classList={{ "border-frame bg-base-300 text-base-content": candidate.id === page()?.id, "border-line bg-base-200 text-base-content/70 hover:text-base-content": candidate.id !== page()?.id }}
              aria-pressed={candidate.id === page()?.id} title={pageTitle(candidate)}
              onClick={() => { props.onSelectPage(candidate.id); }}
            >
              {candidate.name}
              <Show when={candidate.games > 0}><span class="tabular-nums">{formatWinRate(candidate.winRate)}</span></Show>
            </button>
          )}
        </For>
      </div>
      <Show when={props.bundle.buildPages.length > 1 ? page() : null}>
        {(active) => <Show when={insightLine(active())}>{(text) => <WhyLine text={text()} />}</Show>}
      </Show>
      <Show when={page()}>
        {(active) => <PageRows page={active()} bundle={props.bundle} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />}
      </Show>
    </div>
  );
}
