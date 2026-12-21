import { For, Show, type JSX } from "solid-js";

import { formatGameTime, formatMatchDate, formatModeLabel } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl, championSplashUrl } from "../shared/icons";
import { ItemIcon } from "../shared/ItemIcon";
import type { Finding, MatchDebrief, MatchOutcome, MatchRecord, Purchase } from "../shared/types";

export const OUTCOME_LABELS: Readonly<Record<MatchOutcome, string>> = { win: "Victoire", loss: "Défaite", unknown: "Résultat inconnu" };
export const OUTCOME_TONES: Readonly<Record<MatchOutcome, string>> = { win: "text-success", loss: "text-error", unknown: "text-muted" };
export const isAram = (record: MatchRecord): boolean => record.mode === "aram" || record.mode === "aramMayhem";
export const formatKda = (record: { readonly kills: number; readonly deaths: number; readonly assists: number }): string =>
  `${String(record.kills)}/${String(record.deaths)}/${String(record.assists)}`;
const csPerMinute = (record: MatchRecord): string =>
  (record.creepScore / Math.max(1, record.durationSec / 60)).toFixed(1).replace(".", ",");

export function DebriefPoster(props: { readonly record: MatchRecord; readonly compact?: boolean }): JSX.Element {
  const compact = (): boolean => props.compact === true;
  const meta = (): readonly string[] =>
    [compact() ? t(OUTCOME_LABELS[props.record.outcome]) : null, formatModeLabel(props.record.mode), formatGameTime(props.record.durationSec), formatMatchDate(props.record.endedAtMs), props.record.page]
      .filter((part): part is string => part !== null && part !== "");
  return (
    <header class="relative overflow-hidden border-b border-line" classList={{ "h-[148px]": !compact(), "h-[116px] @max-[560px]:h-[100px]": compact() }}>
      <Show when={championSplashUrl(props.record.champion)}>
        {(src) => <img src={src()} alt="" draggable={false} class="absolute -top-10 right-0 w-[78%] opacity-75" />}
      </Show>
      <div class="absolute inset-0 bg-[linear-gradient(90deg,var(--color-base-100)_22%,rgb(10_11_13/0.75)_50%,rgb(10_11_13/0.1)_100%),linear-gradient(0deg,var(--color-base-100)_0%,transparent_55%)]" />
      <div class="absolute bottom-4 flex items-end gap-4" classList={{ "inset-x-6": !compact(), "inset-x-4": compact() }}>
        <div class="min-w-0">
          <Show when={!compact()}>
            <p class={`scio-label font-bold ${OUTCOME_TONES[props.record.outcome]}`}>{t(OUTCOME_LABELS[props.record.outcome])}</p>
          </Show>
          <div class="mt-1 flex items-center gap-2.5">
            <span class="truncate font-display leading-[1.15] tracking-[-0.04em]" classList={{ "text-[34px] font-bold": !compact(), "text-[24px]": compact() }}>{props.record.champion}</span>
            <Show when={props.record.opponent}>
              {(opponent) => (
                <>
                  <span class="text-sm text-muted">{t("contre")}</span>
                  <GameIcon src={championIconUrl(opponent())} label={opponent()} size={24} round />
                  <span class="text-sm font-medium">{opponent()}</span>
                </>
              )}
            </Show>
          </div>
          <p class="mt-2 flex gap-3 truncate text-xs tabular-nums text-muted">
            <For each={meta()}>{(part, index) => <span classList={{ "text-base-content": compact() && index() === 0 }}>{part}</span>}</For>
          </p>
        </div>
        <span class="flex-1" />
        <div class="shrink-0 text-right">
          <p class="font-display tabular-nums" classList={{ "text-2xl font-bold": !compact(), "text-[24px]": compact() }}>{formatKda(props.record)}</p>
          <p class="mt-1 flex justify-end gap-3 text-xs tabular-nums text-base-content/70">
            <span>{props.record.creepScore}&nbsp;CS</span>
            <span>{csPerMinute(props.record)}&nbsp;CS/min</span>
          </p>
        </div>
      </div>
    </header>
  );
}

export function FindingCard(props: { readonly finding: Finding }): JSX.Element {
  const keep = (): boolean => props.finding.kind === "peakLead";
  return (
    <div class="rounded-[10px] border border-line bg-panel px-3.5 py-3">
      <p class="mb-1.5 flex items-center gap-2">
        <Icon name={keep() ? "check" : "alert"} size={13} class={keep() ? "text-base-content/70" : "text-warning"} />
        <span class="scio-label" classList={{ "text-warning": !keep() }}>{keep() ? t("À garder") : t("À corriger")}</span>
      </p>
      <p class="text-[13px]">{props.finding.text}</p>
      <p class="mt-1 text-[12.5px] text-base-content/70">→ {props.finding.advice}</p>
    </div>
  );
}

export function PurchasesBlock(props: { readonly record: MatchRecord }): JSX.Element {
  const judged = (): readonly Purchase[] => props.record.timeline.purchases.filter((p) => p.recommended !== null);
  const followed = (): number => judged().filter((p) => p.recommended === true).length;
  return (
    <section class="grid gap-7" classList={{ "@2xl:grid-cols-[minmax(0,1fr)_auto]": props.record.augments.length > 0 }}>
      <Show when={props.record.timeline.purchases.length > 0}>
        <div>
          <div class="mb-2.5 flex items-baseline gap-3">
            <h3 class="scio-label">{t("Achats")}</h3>
            <span class="flex-1" />
            <Show when={judged().length > 0}><span class="text-[11.5px] tabular-nums text-muted">{followed()}/{judged().length} {t("dans le plan Scio")}</span></Show>
          </div>
          <ul class="flex flex-wrap gap-2.5">
            <For each={props.record.timeline.purchases}>
              {(purchase) => (
                <li class="flex flex-col items-center gap-0.5">
                  <span class="relative">
                    <ItemIcon id={purchase.itemId} name={purchase.name} size={30} />
                    <Show when={purchase.recommended === false}>
                      <span class="absolute -right-1 -bottom-1 flex h-3.5 w-3.5 items-center justify-center rounded-full bg-warning text-base-100" role="img" aria-label={t("Hors plan")}>
                        <Icon name="close" size={9} />
                      </span>
                    </Show>
                  </span>
                  <span class="text-[10px] tabular-nums text-muted">{formatGameTime(purchase.sec)}</span>
                </li>
              )}
            </For>
          </ul>
        </div>
      </Show>
      <Show when={props.record.augments.length > 0}>
        <div>
          <h3 class="scio-label mb-2.5">{t("Augments")}</h3>
          <ul class="space-y-1 text-[12.5px]"><For each={props.record.augments}>{(augment) => <li>{augment}</li>}</For></ul>
        </div>
      </Show>
    </section>
  );
}

export function LessonBlock(props: { readonly debrief: MatchDebrief; readonly summarizing: boolean; readonly onSummarize: () => void }): JSX.Element {
  return (
    <Show
      when={props.debrief.record.lesson}
      fallback={
        <button type="button" class="btn btn-sm btn-neutral border-frame text-base-content" disabled={props.summarizing} onClick={() => { props.onSummarize(); }}>
          {props.summarizing ? t("Synthèse en cours…") : t("Synthèse IA (1 appel)")}
        </button>
      }
    >
      {(lesson) => <div class="space-y-1"><h3 class="scio-label">{t("Leçon IA")}</h3><p class="text-sm">{lesson()}</p></div>}
    </Show>
  );
}
