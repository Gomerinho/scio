import { createSignal, For, Show, type JSX } from "solid-js";

import { formatGameTime, formatGold, formatGoldDiff, formatPercent } from "../shared/format";
import type {
  EnemyThreatProfile,
  InGameState,
  MatchDecision,
  PlayerGoldBreakdown,
} from "../shared/types";

interface GoldThreatWidgetProps {
  readonly game: InGameState;
  readonly decision: MatchDecision | null;
  readonly interactive: boolean;
}

function DamageSplitBar(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  const apPct = (): number => Math.round(props.threat.magicShare * 100);
  const adPct = (): number => Math.round(props.threat.physicalShare * 100);
  const truePct = (): number => Math.max(0, 100 - apPct() - adPct());

  return (
    <div class="mt-2 space-y-1">
      <div class="flex h-2 w-full overflow-hidden rounded-full bg-base-300/70">
        <div class="bg-info" style={{ width: `${String(apPct())}%` }} />
        <div class="bg-warning" style={{ width: `${String(adPct())}%` }} />
        <div class="bg-error" style={{ width: `${String(truePct())}%` }} />
      </div>
      <div class="flex items-center justify-between text-[11px] text-base-content/75 tabular-nums">
        <span class="text-info">{formatPercent(props.threat.magicShare)} AP</span>
        <span class="text-warning">{formatPercent(props.threat.physicalShare)} AD</span>
        <span class="text-error">{formatPercent(props.threat.trueShare)} Brut</span>
      </div>
    </div>
  );
}

function PrimaryThreatRow(props: { readonly threat: EnemyThreatProfile }): JSX.Element {
  return (
    <Show when={props.threat.primaryThreat}>
      {(primary) => (
        <div class="mt-2 rounded bg-error/10 px-2 py-1.5 border border-error/30">
          <div class="flex items-center justify-between gap-2 text-xs">
            <span class="font-semibold text-error">
              Menace #1 : {primary().champion}
              <span class="ml-1 text-base-content/65 font-normal">Niv. {primary().level}</span>
            </span>
            <span class="text-[11px] text-base-content/70 tabular-nums">
              {formatGold(primary().equippedGold)}
            </span>
          </div>
          <Show when={primary().tags.length > 0}>
            <div class="mt-1 flex flex-wrap gap-1">
              <For each={primary().tags}>
                {(tag) => <span class="badge badge-error badge-outline badge-xs">{tag}</span>}
              </For>
            </div>
          </Show>
        </div>
      )}
    </Show>
  );
}

function UnspentGoldList(props: { readonly players: readonly PlayerGoldBreakdown[] }): JSX.Element {
  const enemies = (): readonly PlayerGoldBreakdown[] =>
    props.players.filter((player) => !player.isAlly);

  return (
    <div class="mt-2 space-y-1 border-t border-base-300/60 pt-2">
      <p class="text-[10px] uppercase tracking-wider text-base-content/55">
        Inventaires ennemis &amp; or estimé
      </p>
      <For each={enemies()}>
        {(enemy) => (
          <div class="flex items-center justify-between text-[11px] tabular-nums">
            <span class="font-medium">{enemy.champion}</span>
            <div class="flex items-center gap-1.5">
              <span class="text-base-content/70">{formatGold(enemy.equippedGold)}</span>
              <Show when={enemy.unspentAlert}>
                <span class="badge badge-warning badge-xs">
                  ~{formatGold(enemy.estimatedUnspentGold)}
                </span>
              </Show>
            </div>
          </div>
        )}
      </For>
    </div>
  );
}

export function GoldThreatWidget(props: GoldThreatWidgetProps): JSX.Element {
  const [hovered, setHovered] = createSignal(false);
  const teamDiff = (): number => props.decision?.gold.teamGoldDiff ?? props.game.teamGoldDiff;
  const showDetails = (): boolean => props.interactive || hovered();

  return (
    <section
      class="scio-surface rounded-box p-3"
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-base-content/65">
          Gold &amp; Menace
        </span>
        <span class="badge badge-neutral badge-xs tabular-nums">
          {formatGameTime(props.game.gameTimeSec)}
        </span>
      </div>

      <div class="mt-1.5 flex items-baseline justify-between gap-2">
        <span
          class="text-2xl font-bold tabular-nums leading-none"
          classList={{
            "text-success": teamDiff() >= 0,
            "text-error": teamDiff() < 0,
          }}
        >
          {formatGoldDiff(teamDiff())}
        </span>
        <Show when={props.decision?.gold.laneDiff}>
          {(lane) => (
            <span class="text-[11px] text-base-content/75 tabular-nums">
              vs {lane().opponentChampion} :{" "}
              <strong
                classList={{
                  "text-success": lane().diff >= 0,
                  "text-error": lane().diff < 0,
                }}
              >
                {formatGoldDiff(lane().diff)}
              </strong>
            </span>
          )}
        </Show>
      </div>

      <Show when={props.decision?.threat}>
        {(threat) => (
          <>
            <DamageSplitBar threat={threat()} />
            <PrimaryThreatRow threat={threat()} />
            <Show when={threat().alerts.length > 0}>
              <div class="mt-2 flex flex-wrap gap-1">
                <For each={threat().alerts}>
                  {(alert) => <span class="badge badge-warning badge-xs">{alert}</span>}
                </For>
              </div>
            </Show>
          </>
        )}
      </Show>

      <Show when={showDetails() && props.decision !== null}>
        <UnspentGoldList players={props.decision?.gold.players ?? []} />
      </Show>
    </section>
  );
}
