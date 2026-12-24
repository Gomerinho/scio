import { For, Show, type JSX } from "solid-js";

import { BootsItem, BuildStep, LaterItems, SituationItems, SoloBuild, StarterItems } from "../shared/BuildParts";
import { BuildPicker } from "../shared/BuildPicker";
import { activePage, matchedPage } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type { BuildChoice, BuildPage, ChampSelectBundle, FlashKey } from "../shared/types";

const FLASH_ID = 4;

function SpellKeys(props: { readonly spells: readonly [number, number]; readonly flashKey: FlashKey; readonly onSetFlashKey: (key: FlashKey) => void }): JSX.Element {
  const otherKey = (): FlashKey => (props.flashKey === "d" ? "f" : "d");
  const swapLabel = (): string => `${t("Saut éclair sur")} ${otherKey().toUpperCase()}`;
  return (
    <BuildStep label={t("Sorts")}>
      {() => (
        <div class="flex items-center gap-2">
          <For each={props.spells}>
            {(id, idx) => (
              <span class="flex items-center gap-1">
                <GameIcon src={summonerIconById(id)} label={summonerSpellName(id)} size={36} radius={4} title={summonerSpellName(id)} />
                <b class="w-3 text-xs font-semibold text-muted">{idx() === 0 ? "D" : "F"}</b>
              </span>
            )}
          </For>
          <Show when={props.spells.includes(FLASH_ID)}>
            <button type="button" class="grid size-8 place-items-center rounded-sm text-muted hover:bg-panel hover:text-base-content" aria-label={swapLabel()} title={swapLabel()} onClick={() => { props.onSetFlashKey(otherKey()); }}>
              <Icon name="swap" size={16} />
            </button>
          </Show>
        </div>
      )}
    </BuildStep>
  );
}

export function BuildCard(props: {
  readonly bundle: ChampSelectBundle;
  readonly buildChoice: BuildChoice;
  readonly flashKey: FlashKey;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const page = (): BuildPage | null => activePage(props.bundle.buildPages, props.buildChoice.pageId);
  const noteOf = (entry: BuildPage): string | null => {
    const { pageId, remembered } = props.buildChoice;
    if (!remembered || matchedPage(props.bundle.buildPages, pageId)?.id !== entry.id) { return null; }
    return entry.id === pageId ? t("Ton build gardé") : t("Proche de ton choix");
  };
  const choice = (): boolean => props.bundle.buildPages.length > 1;
  return (
    <Show when={page()} fallback={<p class="text-muted">{t("Pas encore de build pour ce champion à ce rôle.")}</p>}>
      {(active) => (
        <section class="@container space-y-6">
          <Show when={choice()} fallback={<SoloBuild page={active()} />}>
            <BuildPicker pages={props.bundle.buildPages} activeId={active().id} noteOf={noteOf} onSelect={props.onSelectPage} />
          </Show>
          <div class="flex flex-wrap gap-x-12 gap-y-6 pt-2">
            <StarterItems items={active().starterItems.length > 0 ? active().starterItems : props.bundle.starterItems} />
            <Show when={active().summonerSpells ?? props.bundle.meta.summonerSpells}>
              {(spells) => <SpellKeys spells={spells()} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />}
            </Show>
            <Show when={choice()}><BootsItem page={active()} /></Show>
            <LaterItems page={active()} />
          </div>
          <SituationItems page={active()} label={t("Selon la partie")} />
        </section>
      )}
    </Show>
  );
}
