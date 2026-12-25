import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, type JSX } from "solid-js";

import { playObjectiveReminderTone } from "../shared/audio";
import { formatCooldown } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { championIconUrl, itemIconUrl, summonerIconByName } from "../shared/icons";
import { copyText, subscribeFlashTimer } from "../shared/ipc";
import { runeIconUrl } from "../shared/runes";
import type { EnemySummonerCooldowns, FocusCue, InGameState, MatchDecision, SummonerSpellCooldown } from "../shared/types";
import { HoverPanel } from "./OverlayLayoutChrome";
import { copyButtonLabel, copyTimersText, FLASH_REMINDER_SEC, flashTarget, isFlashSpell, soonestFlashCue, type TimerControls, useSummonerTimers } from "./summoner-timers";

const COPIED_FEEDBACK_MS = 1500;

function SpellButton(props: {
  readonly spell: SummonerSpellCooldown;
  readonly remainingSec: number;
  readonly reminder: boolean;
  readonly soundAlerts: boolean;
  readonly onStart: () => void;
  readonly onAdjust: (deltaSec: number) => void;
  readonly onReset: () => void;
}): JSX.Element {
  const running = (): boolean => props.remainingSec > 0;
  const reminderDue = createMemo(() => props.reminder);
  createEffect(on(reminderDue, (due) => { if (due && props.soundAlerts) { playObjectiveReminderTone("t30"); } }, { defer: true }));
  const sweep = (): string => `${String(Math.min(100, (props.remainingSec / Math.max(1, props.spell.realCooldownSec)) * 100))}%`;
  return (
    <button
      type="button"
      class="relative flex shrink-0 overflow-hidden rounded-[3px] ring-1 transition-shadow duration-300"
      classList={{ "ring-error/80": running() && !props.reminder, "ring-2 ring-warning": props.reminder, "ring-frame hover:ring-accent": !running() }}
      onClick={() => { if (running()) { props.onReset(); } else { props.onStart(); } }}
      onContextMenu={(event) => { event.preventDefault(); props.onReset(); }}
      onWheel={(event) => { if (running()) { event.preventDefault(); props.onAdjust(event.deltaY > 0 ? -10 : 10); } }}
    >
      <GameIcon src={summonerIconByName(props.spell.name)} label={props.spell.name} size={24} class={running() ? "grayscale" : ""} />
      <Show when={running()}>
        <span class="scio-cooldown absolute inset-0" style={{ "--cd": sweep() }} />
        <span class="absolute inset-0 flex items-center justify-center text-[10px] font-semibold text-white tabular-nums [text-shadow:0_1px_2px_#000]">
          {formatCooldown(props.remainingSec)}
        </span>
      </Show>
    </button>
  );
}

function EnemySummonerRow(props: {
  readonly enemy: EnemySummonerCooldowns;
  readonly controls: TimerControls;
  readonly soundAlerts: boolean;
  readonly onQuickAction: () => void;
}): JSX.Element {
  return (
    <div class="flex items-center gap-1">
      <GameIcon src={championIconUrl(props.enemy.champion)} label={props.enemy.champion} size={24} round title={props.enemy.champion} />
      <For each={[0, 1] as const}>
        {(index) => {
          const spell = (): SummonerSpellCooldown => props.enemy.spells[index];
          const remaining = (): number => props.controls.remainingFor(props.enemy.champion, index);
          return (
            <SpellButton
              spell={spell()} remainingSec={remaining()}
              reminder={isFlashSpell(spell().name) && remaining() > 0 && remaining() <= FLASH_REMINDER_SEC}
              soundAlerts={props.soundAlerts}
              onStart={() => { props.controls.start(props.enemy.champion, index, spell().realCooldownSec); props.onQuickAction(); }}
              onAdjust={(delta) => { props.controls.adjust(props.enemy.champion, index, delta); }}
              onReset={() => { props.controls.reset(props.enemy.champion, index); }}
            />
          );
        }}
      </For>
      <Show when={props.enemy.hasLucidityBoots || props.enemy.hasCosmicInsight}>
        <div class="flex flex-col gap-0.5" title={`Hâte d'invocateur +${String(props.enemy.totalSummonerHaste)}`}>
          <Show when={props.enemy.hasLucidityBoots}><GameIcon src={itemIconUrl(3158)} label="Bottes de lucidité" size={11} /></Show>
          <Show when={props.enemy.hasCosmicInsight}><GameIcon src={runeIconUrl(8347)} label="Savoir cosmique" size={11} round /></Show>
        </div>
      </Show>
    </div>
  );
}

function CopyTimersButton(props: { readonly text: () => string }): JSX.Element {
  const [copied, setCopied] = createSignal(false);
  let resetId: number | undefined;
  onCleanup(() => { window.clearTimeout(resetId); });
  return (
    <button
      type="button"
      class="btn btn-ghost btn-xs h-5 min-h-0 w-full px-1 text-[10px]"
      onClick={() => {
        void copyText(props.text()).then(() => {
          setCopied(true);
          window.clearTimeout(resetId);
          resetId = window.setTimeout(() => { setCopied(false); }, COPIED_FEEDBACK_MS);
        });
      }}
    >
      {copyButtonLabel(copied())}
    </button>
  );
}

export function SummonersWidget(props: {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly expanded: boolean;
  readonly soundAlerts: boolean;
  readonly onQuickAction: () => void;
  readonly onFlashCue: (cue: FocusCue | null) => void;
}): JSX.Element {
  const controls = useSummonerTimers(() => props.game);
  const enemies = (): readonly EnemySummonerCooldowns[] => props.decision?.enemySummoners ?? [];
  const copyPayload = (): string => copyTimersText(enemies(), controls.remainingFor, props.game.gameTimeSec);

  createEffect(() => { props.onFlashCue(soonestFlashCue(enemies(), controls.remainingFor, props.game.gameTimeSec)); });
  onCleanup(() => { props.onFlashCue(null); });
  onMount(() => {
    const unlisten = subscribeFlashTimer((roleIndex) => {
      const target = flashTarget(enemies(), roleIndex);
      if (target !== null) { controls.start(target.champion, target.index, target.cooldownSec); }
    });
    onCleanup(() => { void unlisten.then((stop) => { stop(); }); });
  });

  return (
    <section class="scio-surface relative w-max space-y-1 rounded-box p-2">
      <For each={enemies()}>
        {(enemy) => <EnemySummonerRow enemy={enemy} controls={controls} soundAlerts={props.soundAlerts} onQuickAction={props.onQuickAction} />}
      </For>
      <Show when={copyPayload() !== ""}><CopyTimersButton text={copyPayload} /></Show>
      <Show when={props.expanded && enemies().length > 0}>
        <HoverPanel
          class="pointer-events-none w-max text-[10px] leading-snug tabular-nums"
          renderBody={() => (
            <>
              <For each={enemies()}>
                {(enemy) => (
                  <p class="flex gap-2">
                    <span class="font-semibold">{enemy.champion}</span>
                    <For each={enemy.spells}>{(spell) => <span class="text-muted">{spell.name} {formatCooldown(spell.realCooldownSec)}</span>}</For>
                    <Show when={enemy.totalSummonerHaste > 0}><span class="text-muted">hâte +{enemy.totalSummonerHaste}</span></Show>
                  </p>
                )}
              </For>
              <p class="pt-1 text-muted">Clic : lancer ou annuler</p>
              <p class="text-muted">Clic droit annule, molette ajuste de 10 s</p>
            </>
          )}
        />
      </Show>
    </section>
  );
}
