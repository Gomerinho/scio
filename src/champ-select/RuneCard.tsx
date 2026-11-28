import { For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { runeIconUrl, runeName } from "../shared/runes";
import type { ChampSelectState, RunePageRecommendation } from "../shared/types";

function normalizeRunePageName(name: string): string {
  return name.replace(/^Scio\s*[•-]\s*/iu, "").trim().toLowerCase();
}

function RuneIcon(props: { readonly id: number; readonly size: number; readonly class?: string }): JSX.Element {
  return (
    <GameIcon
      src={runeIconUrl(props.id)}
      label={runeName(props.id)}
      size={props.size}
      round
      title={runeName(props.id)}
      class={`bg-base-300/70 ${props.class ?? ""}`}
    />
  );
}

function RuneTrees(props: { readonly page: RunePageRecommendation }): JSX.Element {
  const keystone = (): number | undefined => props.page.selectedPerkIds[0];
  const primaryMinor = (): readonly number[] => props.page.selectedPerkIds.slice(1, 4);
  const secondary = (): readonly number[] => props.page.selectedPerkIds.slice(4, 6);

  return (
    <div class="grid grid-cols-[1fr_auto] gap-x-5 gap-y-3">
      <div class="space-y-2">
        <div class="flex items-center gap-1.5">
          <RuneIcon id={props.page.primaryStyleId} size={18} class="bg-transparent!" />
          <span class="text-xs font-semibold">{runeName(props.page.primaryStyleId)}</span>
        </div>
        <Show when={keystone()}>
          {(id) => (
            <div class="flex items-center gap-2.5">
              <RuneIcon id={id()} size={46} class="ring-1 ring-accent/60" />
              <span class="text-sm font-semibold">{runeName(id())}</span>
            </div>
          )}
        </Show>
        <div class="flex gap-2 pl-1">
          <For each={primaryMinor()}>{(id) => <RuneIcon id={id} size={30} />}</For>
        </div>
      </div>
      <div class="space-y-2">
        <div class="flex items-center gap-1.5">
          <RuneIcon id={props.page.subStyleId} size={18} class="bg-transparent!" />
          <span class="text-xs font-semibold">{runeName(props.page.subStyleId)}</span>
        </div>
        <div class="flex gap-2">
          <For each={secondary()}>{(id) => <RuneIcon id={id} size={30} />}</For>
        </div>
        <Show when={props.page.statShardIds.length > 0}>
          <div class="flex gap-1.5 pt-1">
            <For each={props.page.statShardIds}>{(id) => <RuneIcon id={id} size={20} />}</For>
          </div>
        </Show>
      </div>
    </div>
  );
}

export function RuneCard(props: {
  readonly state: ChampSelectState;
  readonly runePage: RunePageRecommendation | null;
  readonly onImportRunes: (page: RunePageRecommendation | null) => void;
}): JSX.Element {
  const isImported = (): boolean => {
    if (!props.state.runesImported) {
      return false;
    }
    return props.runePage === null || normalizeRunePageName(props.state.runePageName) === normalizeRunePageName(props.runePage.name);
  };

  return (
    <div class="scio-panel flex flex-col gap-4 p-4">
      <div class="flex items-center justify-between gap-2">
        <span class="scio-label">Runes</span>
        <div class="flex items-center gap-2 text-[11px]">
          <Show when={props.runePage?.matchupSpecific === true}>
            <span class="rounded-sm bg-accent/15 px-1.5 font-semibold text-accent">Spécifique au matchup</span>
          </Show>
          <Show when={props.runePage}>
            {(page) => <span class="font-semibold text-success tabular-nums">{formatWinRate(page().winRate)} WR</span>}
          </Show>
        </div>
      </div>
      <Show when={props.runePage} fallback={<p class="text-sm text-base-content/60">{props.state.runePageName}</p>}>
        {(page) => <RuneTrees page={page()} />}
      </Show>
      <div class="mt-auto space-y-1.5">
        <button
          type="button"
          class="btn btn-sm w-full"
          classList={{ "btn-success btn-outline": isImported(), "btn-primary": !isImported() }}
          onClick={() => { props.onImportRunes(props.runePage); }}
        >
          {isImported() ? "✓ Runes importées" : "Importer dans le client"}
        </button>
        <p class="text-center text-[10px] text-muted">Import uniquement sur ton clic, conforme aux règles Riot.</p>
      </div>
    </div>
  );
}
