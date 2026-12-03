import { For, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl } from "../shared/icons";
import type { BenchPick, ChampSelectState, DraftPick } from "../shared/types";
import { BenchStrip } from "./BenchPanel";

const RING = "ring-[1.5px] ring-offset-2 ring-offset-panel";

function AllyPortraits(props: { readonly picks: readonly DraftPick[] }): JSX.Element {
  return (
    <div class="flex items-center gap-[7px]">
      <span class="scio-label mr-1.5">{t("Alliés")}</span>
      <For each={props.picks}>
        {(pick) => (
          <GameIcon
            src={championIconUrl(pick.champion)}
            label={pick.champion}
            size={30}
            radius={9}
            title={pick.champion}
            class={pick.isLocalPlayer ? `${RING} ring-base-content` : ""}
          />
        )}
      </For>
    </div>
  );
}

function BanPortraits(props: { readonly bans: readonly string[] }): JSX.Element {
  return (
    <Show when={props.bans.length > 0}>
      <div class="mx-auto flex items-center gap-[5px]">
        <span class="scio-label mr-1.5">{t("Bans")}</span>
        <For each={props.bans}>
          {(ban) => (
            <GameIcon src={championIconUrl(ban)} label={ban} size={22} radius={6} title={ban} class="opacity-40 grayscale" />
          )}
        </For>
      </div>
    </Show>
  );
}

function EnemyPortraits(props: {
  readonly picks: readonly DraftPick[];
  readonly opponent: string;
  readonly onSelectOpponent: (championName: string | null) => void;
  readonly detected: string;
}): JSX.Element {
  return (
    <div class="ml-auto flex items-center gap-[7px]">
      <For each={props.picks}>
        {(pick) => (
          <button
            type="button"
            class="rounded-[9px] transition-opacity hover:opacity-80"
            aria-label={`${t("Choisir")} ${pick.champion} ${t("comme vis-à-vis")}`}
            aria-pressed={pick.champion === props.opponent}
            onClick={() => { props.onSelectOpponent(pick.champion === props.detected ? null : pick.champion); }}
          >
            <GameIcon
              src={championIconUrl(pick.champion)}
              label={pick.champion}
              size={30}
              radius={9}
              title={pick.champion}
              class={pick.champion === props.opponent ? `${RING} ring-error` : ""}
            />
          </button>
        )}
      </For>
      <span class="scio-label ml-1.5">{t("Ennemis")}</span>
    </div>
  );
}

export function TeamStrip(props: {
  readonly cs: ChampSelectState;
  readonly opponent: string;
  readonly isAram: boolean;
  readonly bench: readonly BenchPick[];
  readonly onSelectOpponent: (championName: string | null) => void;
}): JSX.Element {
  return (
    <div class="flex items-center gap-4 border-t border-line px-7 py-2">
      <AllyPortraits picks={props.cs.allies} />
      <Show
        when={!props.isAram}
        fallback={<BenchStrip bench={props.bench} />}
      >
        <BanPortraits bans={props.cs.bans} />
        <EnemyPortraits
          picks={props.cs.enemies}
          opponent={props.opponent}
          detected={props.cs.detectedOpponent}
          onSelectOpponent={props.onSelectOpponent}
        />
      </Show>
    </div>
  );
}
