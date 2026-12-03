import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { championSplashUrl, roleKey } from "../shared/icons";
import { runeEffect, runeIconUrl, runeName } from "../shared/runes";
import type { InGameState, PlayerSnapshot } from "../shared/types";

const NAME_MAX_PX = 56;
const NAME_GLYPH_EM = 0.62;
const SPLASH_VEIL = "bg-[linear-gradient(180deg,rgb(10_11_13/0.35)_0%,rgb(10_11_13/0.55)_34%,rgb(10_11_13/0.94)_58%,#0a0b0d_100%)]";

function nameSize(name: string): string {
  return `min(${String(NAME_MAX_PX)}px, calc(100cqw / ${String(Math.max(name.length, 1) * NAME_GLYPH_EM)}))`;
}

function levelLine(player: PlayerSnapshot | undefined): string {
  if (player === undefined) {
    return "";
  }
  const role = roleKey(player.role);
  return role === null ? `Niv. ${String(player.level)}` : `Niv. ${String(player.level)} · ${formatRoleLabel(role)}`;
}

function RuneImage(props: { readonly id: number; readonly class: string }): JSX.Element {
  return (
    <Show when={runeIconUrl(props.id)}>
      {(src) => <img src={src()} alt="" draggable={false} class={`shrink-0 ${props.class}`} />}
    </Show>
  );
}

function Keystone(props: { readonly id: number }): JSX.Element {
  return (
    <div class="grid grid-cols-[40px_minmax(0,1fr)] items-center gap-x-3.5 lg:grid-cols-[52px_minmax(0,1fr)]">
      <RuneImage id={props.id} class="size-10 lg:size-[52px]" />
      <div class="min-w-0">
        <p class="font-display text-base font-bold lg:text-lg">{runeName(props.id)}</p>
        <Show when={runeEffect(props.id)}>{(effect) => <p class="text-[12.5px] text-base-content/70">{effect()}</p>}</Show>
      </div>
    </div>
  );
}

function RuneCell(props: { readonly id: number }): JSX.Element {
  return (
    <div class="flex min-w-0 flex-col items-start gap-1.5 leading-tight">
      <RuneImage id={props.id} class="size-[30px]" />
      <span class="text-xs font-semibold">{runeName(props.id)}</span>
      <Show when={runeEffect(props.id)}>{(effect) => <span class="text-[11.5px] text-base-content/70 max-lg:hidden">{effect()}</span>}</Show>
    </div>
  );
}

function RunePage(props: { readonly ids: readonly number[] }): JSX.Element {
  return (
    <Show when={props.ids[0]}>
      {(keystone) => (
        <div class="space-y-3">
          <Keystone id={keystone()} />
          <div class="grid grid-cols-3 gap-2">
            <For each={props.ids.slice(1, 4)}>{(id) => <RuneCell id={id} />}</For>
          </div>
          <div class="h-px bg-line" />
          <div class="grid grid-cols-2 gap-2">
            <For each={props.ids.slice(4, 6)}>{(id) => <RuneCell id={id} />}</For>
          </div>
        </div>
      )}
    </Show>
  );
}

export function ChampionColumn(props: { readonly game: InGameState }): JSX.Element {
  const local = (): PlayerSnapshot | undefined => props.game.players.find((player) => player.isLocalPlayer);
  const champion = (): string => props.game.activeChampion;

  return (
    <aside class="relative min-h-0 overflow-hidden border-r border-line">
      <Show when={championSplashUrl(champion())}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute inset-0 size-full object-cover [object-position:50%_18%]" />}
      </Show>
      <div class={`absolute inset-0 ${SPLASH_VEIL}`} />
      <div class="@container relative flex h-full flex-col overflow-y-auto px-6 pt-[22px] pb-[18px]">
        <p class="scio-label text-base-content/70">{levelLine(local())}</p>
        <h1
          class="mt-3 font-display leading-[0.95] font-bold tracking-[-0.02em] whitespace-nowrap"
          style={{ "font-size": nameSize(champion()) }}
        >
          {champion()}
        </h1>
        <div class="mt-auto pt-6">
          <Show
            when={props.game.runePerkIds.length > 0}
            fallback={<Show when={local()?.keystoneRune}>{(name) => <p class="font-display text-lg font-bold">{name()}</p>}</Show>}
          >
            <RunePage ids={props.game.runePerkIds} />
          </Show>
        </div>
      </div>
    </aside>
  );
}
