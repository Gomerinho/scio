import { For, Show, type JSX } from "solid-js";

import { BootsItem, BuildStep, LaterItems, SituationItems, SoloBuild, StarterItems } from "../shared/BuildParts";
import { BuildPicker } from "../shared/BuildPicker";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type { BuildPage, ExploreResult } from "../shared/types";
import type { ChampionsState } from "./champions-model";

function Spells(props: { readonly spells: readonly [number, number]; readonly base: readonly [number, number] | null; readonly opponent: string | null }): JSX.Element {
  const changed = (id: number): boolean => props.opponent !== null && props.base !== null && !props.base.includes(id);
  const note = (): string | null => {
    const id = props.spells.find((spell) => changed(spell));
    return id === undefined ? null : `${summonerSpellName(id)} ${t("changé contre")} ${props.opponent ?? ""}`;
  };
  return (
    <BuildStep label={t("Sorts")}>
      {() => (
        <>
          <div class="flex gap-2">
            <For each={props.spells}>{(id) => <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={36} radius={4} title={summonerSpellName(id)} />}</For>
          </div>
          <Show when={note()}>{(text) => <p class="mt-1 text-xs text-muted">{text()}</p>}</Show>
        </>
      )}
    </BuildStep>
  );
}

function BuildLine(props: {
  readonly page: BuildPage;
  readonly baseSpells: readonly [number, number] | null;
  readonly opponent: string | null;
  readonly matchupBuild: boolean;
  readonly solo: boolean;
}): JSX.Element {
  return (
    <div class="@container space-y-8">
      <div class="flex flex-wrap gap-x-12 gap-y-6">
        <StarterItems items={props.page.starterItems} />
        <Show when={props.page.summonerSpells}>{(spells) => <Spells spells={spells()} base={props.baseSpells} opponent={props.opponent} />}</Show>
        <Show when={!props.solo}><BootsItem page={props.page} /></Show>
        <LaterItems page={props.page} />
      </div>
      <SituationItems page={props.page} label={props.opponent !== null && props.matchupBuild ? `${t("Contre")} ${props.opponent}` : t("Selon la partie")} />
    </div>
  );
}

function BuildReason(props: { readonly result: ExploreResult; readonly runeIdx: number }): JSX.Element {
  const text = (): string => {
    const missing = props.result.opponent !== null && !props.result.matchupBuild
      ? `${t("Pas de build dédié contre")} ${props.result.opponent} ${t(": trop peu de parties.")}` : null;
    const adaptations = props.result.opponent === null ? [] : (props.result.runePages[props.runeIdx]?.adaptations ?? []);
    return [...adaptations.map((line) => `${line}.`), ...(missing === null ? [] : [missing])].join(" ");
  };
  return <Show when={text() !== ""}><p class="max-w-[72ch] text-muted">{text()}</p></Show>;
}

export function BuildSection(props: { readonly result: ExploreResult; readonly state: ChampionsState }): JSX.Element {
  const pages = (): readonly BuildPage[] => props.result.buildPages;
  const page = (): BuildPage | null => pages().find((entry) => entry.id === props.state.pageId()) ?? pages()[0] ?? null;
  return (
    <Show when={page()} fallback={<p class="text-muted">{t("Pas encore de build pour ce champion à ce rôle.")}</p>}>
      {(active) => (
        <section class="space-y-6">
          <Show when={pages().length > 1} fallback={<SoloBuild page={active()} />}>
            <BuildPicker pages={pages()} activeId={active().id} recommendedFor={props.result.matchupBuild ? props.result.opponent : null} onSelect={(id) => { props.state.setPageId(id); }} />
          </Show>
          <BuildReason result={props.result} runeIdx={props.state.runeIdx()} />
          <BuildLine page={active()} baseSpells={props.result.baseSpells} opponent={props.result.opponent} matchupBuild={props.result.matchupBuild} solo={pages().length === 1} />
        </section>
      )}
    </Show>
  );
}
