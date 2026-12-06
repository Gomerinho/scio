import { For, Show, type JSX } from "solid-js";

import { activePage } from "../shared/BuildPageBoard";
import { formatGamesCount, formatWinRate, isLowSample } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { BuildPage, ChampSelectBundle, FlashKey, PageAlternative, ResolvedItemRef, SkillKey } from "../shared/types";
import { BuildRow, CoreRow, LaterRow, SituationRow, StarterLine } from "./BuildRows";

const CORE_COUNT = 3;
const SITUATION_MAX = 4;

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

function SkillRow(props: { readonly priority: readonly SkillKey[]; readonly order: readonly SkillKey[] }): JSX.Element {
  return (
    <div class="flex flex-wrap items-center gap-x-5 gap-y-2">
      <div class="flex items-center gap-1">
        <For each={props.priority}>
          {(key, idx) => (
            <>
              <Show when={idx() > 0}><Icon name="chevronRight" size={12} class="text-muted" /></Show>
              <b class="grid size-[26px] place-items-center rounded-[7px] border text-[13px] font-bold" classList={{ "border-transparent bg-base-content text-base-100": idx() === 0, "border-frame bg-base-300": idx() > 0 }}>
                {key}
              </b>
            </>
          )}
        </For>
      </div>
      <Show when={props.order.length > 0}>
        <div class="flex items-center gap-1.5" title={props.order.join(" ")}>
          <span class="text-[11px] text-muted">{t("Niv. 1–3")}</span>
          <For each={props.order.slice(0, 3)}>
            {(key) => <b class="grid size-[22px] place-items-center rounded-[6px] border border-line bg-base-200 text-xs font-bold">{key}</b>}
          </For>
        </div>
      </Show>
    </div>
  );
}

function pageTitle(page: BuildPage): string {
  if (page.games <= 0) {
    return t("Preset local");
  }
  const sample = isLowSample(page.games) ? ` · ${t("Échantillon faible")}` : "";
  return `${formatGamesCount(page.games)}${sample}`;
}

function PagePills(props: {
  readonly pages: readonly BuildPage[];
  readonly activeId: string | undefined;
  readonly onSelectPage: (pageId: string) => void;
}): JSX.Element {
  return (
    <For each={props.pages}>
      {(page) => (
        <button
          type="button"
          class="inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-semibold transition-colors"
          classList={{
            "border-frame bg-base-300 text-base-content": page.id === props.activeId,
            "border-line bg-base-200 text-base-content/70 hover:text-base-content": page.id !== props.activeId,
          }}
          aria-pressed={page.id === props.activeId}
          title={pageTitle(page)}
          onClick={() => { props.onSelectPage(page.id); }}
        >
          {page.name}
          <Show when={page.games > 0}>
            <span class="tabular-nums">{formatWinRate(page.winRate)}</span>
          </Show>
        </button>
      )}
    </For>
  );
}

function insightLine(page: BuildPage): string | null {
  const { style, pros, cons } = page.insight;
  const reasons = [...pros.slice(0, 2), ...cons.slice(0, 1).map((con) => `${t("mais")} ${con.charAt(0).toLowerCase()}${con.slice(1)}`)];
  if (style === "") {
    return reasons.length === 0 ? null : reasons.join(" · ");
  }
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
  const starters = (): readonly ResolvedItemRef[] =>
    props.page.starterItems.length > 0 ? props.page.starterItems : props.bundle.starterItems;
  const spells = (): readonly [number, number] | null => props.page.summonerSpells ?? props.bundle.meta.summonerSpells;
  const situation = (): readonly PageAlternative[] => situationalAlternatives(props.page);
  const later = (): BuildPage["items"] => props.page.items.slice(CORE_COUNT);
  const meta = (): ChampSelectBundle["meta"] => props.bundle.meta;
  return (
    <div class="grid gap-2.5 px-4 pt-2.5">
      <BuildRow label={t("Départ")}>
        {() => (
          <StarterLine
            starters={starters()}
            boots={props.page.boots?.item ?? null}
            spells={spells()}
            flashKey={props.flashKey}
            onSetFlashKey={props.onSetFlashKey}
          />
        )}
      </BuildRow>
      <Show when={props.page.items.length > 0}>
        <BuildRow label={t("Cœur")}>{() => <CoreRow slots={props.page.items.slice(0, CORE_COUNT)} />}</BuildRow>
      </Show>
      <Show when={later().length > 0}>
        <BuildRow label={t("Ensuite")}>{() => <LaterRow slots={later()} />}</BuildRow>
      </Show>
      <Show when={situation().length > 0}>
        <BuildRow label={t("Situation")}>{() => <SituationRow alternatives={situation()} />}</BuildRow>
      </Show>
      <Show when={meta().skillPriority.length > 0}>
        <BuildRow label={t("Priorité")}>
          {() => <SkillRow priority={meta().skillPriority} order={meta().skillOrder.slice(0, 18)} />}
        </BuildRow>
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
        <PagePills pages={props.bundle.buildPages} activeId={page()?.id} onSelectPage={props.onSelectPage} />
      </div>
      <Show when={props.bundle.buildPages.length > 1 ? page() : null}>
        {(active) => <Show when={insightLine(active())}>{(text) => <WhyLine text={text()} />}</Show>}
      </Show>
      <Show when={page()}>
        {(active) => (
          <PageRows page={active()} bundle={props.bundle} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />
        )}
      </Show>
    </div>
  );
}
