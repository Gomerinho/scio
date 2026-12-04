import { For, Show, type JSX } from "solid-js";

import { AramModifiers } from "../champ-select/AramModifiers";
import { formatGamesExact, formatWinRate, formatWinRatio } from "../shared/format";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championSplashUrl } from "../shared/icons";
import { createNoteState, MAX_NOTE_LENGTH } from "../shared/MatchupNote";
import type { MatchOutcome, WinRate } from "../shared/memory-types";
import { TierBadge } from "../shared/TierBadge";
import type { ExploreResult } from "./ipc-explorer";

function ordinal(rank: number): string {
  return rank === 1 ? "1er" : `${String(rank)}e`;
}

function Figure(props: { readonly value: string; readonly label: string }): JSX.Element {
  return (
    <div>
      <b class="block font-display text-2xl leading-none font-bold max-[999px]:text-xl tracking-[-0.03em] whitespace-nowrap tabular-nums">{props.value}</b>
      <span class="mt-[5px] block text-[11.5px] whitespace-nowrap text-base-content/70">{props.label}</span>
    </div>
  );
}

function TierFigure(props: { readonly result: ExploreResult; readonly scope: string }): JSX.Element {
  return (
    <Show when={props.result.tier}>
      {(tier) => (
        <div class="flex items-center gap-2.5">
          <TierBadge tier={tier()} size={36} />
          <div class="leading-tight">
            <p class="text-[12.5px] font-semibold whitespace-nowrap">{t("Tier")} {props.scope}</p>
            <Show when={props.result.tierRank}>
              {(rank) => <p class="text-[11.5px] whitespace-nowrap text-muted">{ordinal(rank())} {t("du classement")}</p>}
            </Show>
          </div>
        </div>
      )}
    </Show>
  );
}

export function ChampionHero(props: {
  readonly result: ExploreResult;
  readonly scope: string;
  readonly personal: WinRate | null;
}): JSX.Element {
  const splash = (): string | null => championSplashUrl(props.result.champion);
  return (
    <div class="relative h-[92px] shrink-0 overflow-hidden border-b border-line max-[999px]:h-[78px]">
      <Show when={splash()}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute top-0 right-0 h-full w-[70%] object-cover object-[50%_20%]" />}
      </Show>
      <div class="absolute inset-0 bg-[linear-gradient(90deg,#0a0b0d_30%,rgb(10_11_13/0.8)_50%,rgb(10_11_13/0.45)_78%,rgb(10_11_13/0.7))]" />
      <div class="relative flex h-full items-center gap-7 px-6 max-[999px]:gap-[18px] max-[999px]:px-[18px]">
        <h2 class="font-display text-[40px] leading-none max-[999px]:text-[32px] font-bold tracking-[-0.05em] whitespace-nowrap">{props.result.champion}</h2>
        <div class="flex items-center gap-6">
          <Figure
            value={formatWinRate(props.result.winRate)}
            label={props.result.games > 0 ? `${t("Victoire")} · ${props.result.games.toLocaleString("fr-FR")} p.` : t("Victoire")}
          />
          <TierFigure result={props.result} scope={props.scope} />
          <Show when={props.personal}>
            {(mine) => <Figure value={formatWinRatio(mine().wins, mine().games)} label={`${t("Toi")} · ${formatGamesExact(mine().games)}`} />}
          </Show>
        </div>
        <span class="flex-1" />
        <AramModifiers modifiers={props.result.aramModifiers} compact />
      </div>
    </div>
  );
}

export function NoteBar(props: {
  readonly champion: string;
  readonly opponent: string;
  readonly outcomes: readonly MatchOutcome[];
}): JSX.Element {
  const note = createNoteState(() => ({ champion: props.champion, opponent: props.opponent }));
  let input: HTMLInputElement | undefined;
  return (
    <div class="flex h-12 shrink-0 items-center gap-3.5 border-b border-line px-6 max-[999px]:px-[18px]">
      <span class="scio-label">{t("Ta note")}</span>
      <input
        ref={(el) => { input = el; }}
        type="text"
        value={note.draft()}
        maxLength={MAX_NOTE_LENGTH}
        disabled={note.loading() && !note.failed()}
        placeholder={`${t("Rien encore. Écris ce qui marche contre")} ${props.opponent}.`}
        aria-label={`${t("Note")} ${props.champion} vs ${props.opponent}`}
        class="h-8 min-w-0 flex-1 rounded-md bg-transparent px-2 text-[13px] outline-none placeholder:text-muted focus:bg-panel"
        onInput={(event) => { note.edit(event.currentTarget.value); }}
        onBlur={() => { note.save(); }}
        onKeyDown={(event) => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
      />
      <Show when={note.status()}>
        {(status) => <span class="text-[11.5px]" classList={{ "text-error": note.failed(), "text-muted": !note.failed() }} role="status">{status()}</span>}
      </Show>
      <Show when={props.outcomes.length > 0}>
        <span class="flex gap-[3px]" aria-label={t("Tes derniers duels")}>
          <For each={props.outcomes}>
            {(outcome) => (
              <i
                class="inline-grid size-5 place-items-center rounded-[5px] border border-frame bg-base-200 font-display text-[10px] font-bold not-italic"
                classList={{ "text-success": outcome === "win", "text-error": outcome !== "win" }}
              >
                {outcome === "win" ? "V" : "D"}
              </i>
            )}
          </For>
        </span>
      </Show>
      <button
        type="button"
        class="flex h-7 items-center gap-1.5 text-xs font-semibold text-base-content/70 hover:text-base-content"
        onClick={() => { input?.focus(); }}
      >
        <Icon name="note" size={13} />
        {note.draft() === "" ? t("Écrire") : t("Modifier")}
      </button>
    </div>
  );
}
