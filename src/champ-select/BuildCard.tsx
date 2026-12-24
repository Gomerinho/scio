import { For, Show, type JSX } from "solid-js";

import { BuildStep, BuildTypes, CoreItems, LaterItems, SituationItems, StarterItems, whyText } from "../shared/BuildParts";
import { activePage } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { Gold } from "../shared/Gold";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { summonerIconById } from "../shared/icons";
import { summonerSpellName } from "../shared/runes";
import type { BuildPage, ChampSelectBundle, FlashKey } from "../shared/types";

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
  readonly choicePageId: string | null;
  readonly flashKey: FlashKey;
  readonly onSelectPage: (pageId: string) => void;
  readonly onSetFlashKey: (key: FlashKey) => void;
}): JSX.Element {
  const page = (): BuildPage | null => activePage(props.bundle.buildPages, props.choicePageId);
  return (
    <Show when={page()} fallback={<p class="text-muted">{t("Pas encore de build pour ce champion à ce rôle.")}</p>}>
      {(active) => (
        <section class="@container space-y-6">
          <BuildTypes pages={props.bundle.buildPages} activeId={active().id} recommendedFor={null} onSelect={props.onSelectPage} />
          <Show when={whyText(active(), null, [])}>{(text) => <p class="max-w-[72ch] text-muted">{text()}</p>}</Show>
          <CoreItems page={active()} detail={(item) => <Show when={item.totalGold > 0}><Gold amount={item.totalGold} role="price" class="text-xs text-muted!" /></Show>} />
          <div class="flex flex-wrap gap-x-12 gap-y-6 pt-2">
            <StarterItems items={active().starterItems.length > 0 ? active().starterItems : props.bundle.starterItems} />
            <Show when={active().summonerSpells ?? props.bundle.meta.summonerSpells}>
              {(spells) => <SpellKeys spells={spells()} flashKey={props.flashKey} onSetFlashKey={props.onSetFlashKey} />}
            </Show>
            <LaterItems page={active()} />
          </div>
          <SituationItems page={active()} label={t("Selon la partie")} />
        </section>
      )}
    </Show>
  );
}
