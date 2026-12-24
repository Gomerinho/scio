import { For, Show, type JSX } from "solid-js";

import { formatRoleLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { roleKey } from "../shared/icons";
import { runeEffect, runeIconUrl, runeName } from "../shared/runes";
import type { InGameState, PlayerSnapshot } from "../shared/types";
import { Portrait, PortraitName } from "../shell/Portrait";

function levelLine(player: PlayerSnapshot): string {
  const role = roleKey(player.role);
  const level = `${t("Niveau")} ${String(player.level)}`;
  return role === null ? level : `${level}, ${formatRoleLabel(role)}`;
}

function RuneImage(props: { readonly id: number; readonly size: number }): JSX.Element {
  return <Show when={runeIconUrl(props.id)}>{(src) => <img src={src()} alt="" draggable={false} width={props.size} height={props.size} class="shrink-0" />}</Show>;
}

function Runes(props: { readonly perks: readonly number[]; readonly keystone: number }): JSX.Element {
  return (
    <>
      <div class="mt-6 flex items-center gap-3">
        <RuneImage id={props.keystone} size={40} />
        <div class="min-w-0">
          <p class="font-semibold">{runeName(props.keystone)}</p>
          <p class="text-xs text-muted">{runeEffect(props.keystone)}</p>
        </div>
      </div>
      <ul class="mt-3 grid gap-x-3 gap-y-2 @min-[260px]:grid-cols-2">
        <For each={props.perks.slice(1, 6)}>
          {(id) => <li class="flex min-w-0 items-center gap-2 text-xs" title={runeEffect(id) ?? undefined}><RuneImage id={id} size={20} /><span class="truncate">{runeName(id)}</span></li>}
        </For>
      </ul>
    </>
  );
}

export function LocalPortrait(props: { readonly game: InGameState }): JSX.Element {
  const local = (): PlayerSnapshot | undefined => props.game.players.find((player) => player.isLocalPlayer);
  return (
    <Portrait champion={props.game.activeChampion}>
      {() => (
        <>
          <PortraitName name={props.game.activeChampion} />
          <Show when={local()}>{(player) => <p class="mt-3 text-lg">{levelLine(player())}</p>}</Show>
          <Show when={props.game.runePerkIds[0]} fallback={<Show when={local()?.keystoneRune}>{(name) => <p class="mt-2">{name()}</p>}</Show>}>
            {(keystone) => <Runes perks={props.game.runePerkIds} keystone={keystone()} />}
          </Show>
        </>
      )}
    </Portrait>
  );
}
