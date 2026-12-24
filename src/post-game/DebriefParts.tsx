import { For, Show, type JSX } from "solid-js";

import { formatMatchDate, formatMinuteSecond, formatModeLabel } from "../shared/format";
import { t } from "../shared/i18n";
import { ItemIcon } from "../shared/ItemIcon";
import { Triangle } from "../shared/Triangle";
import type { Finding, FindingKind, MatchDebrief, MatchOutcome, MatchRecord, Purchase } from "../shared/types";
import { Portrait, PortraitName } from "../shell/Portrait";

const OUTCOME_LABELS: Readonly<Record<MatchOutcome, string>> = { win: "Victoire", loss: "Défaite", unknown: "Résultat inconnu" };
const OUTCOME_TONES: Readonly<Record<MatchOutcome, string>> = { win: "text-info", loss: "text-error", unknown: "text-muted" };
const TOLD_ELSEWHERE: ReadonlySet<FindingKind> = new Set(["gearLost", "gearWon", "purchases"]);

export const isAram = (record: MatchRecord): boolean => record.mode === "aram" || record.mode === "aramMayhem";
export const formatKda = (record: { readonly kills: number; readonly deaths: number; readonly assists: number }): string =>
  `${String(record.kills)}/${String(record.deaths)}/${String(record.assists)}`;

export function OutcomeWord(props: { readonly outcome: MatchOutcome }): JSX.Element {
  return (
    <span class={`font-semibold whitespace-nowrap ${OUTCOME_TONES[props.outcome]}`}>
      <Show when={props.outcome !== "unknown"}><Triangle up={props.outcome === "win"} class="mr-1 align-middle" /></Show>
      {t(OUTCOME_LABELS[props.outcome])}
    </span>
  );
}

export function GamePortrait(props: { readonly record: MatchRecord }): JSX.Element {
  return (
    <Portrait champion={props.record.champion}>
      {() => (
        <>
          <PortraitName name={props.record.champion} />
          <p class="mt-2 text-lg">
            <OutcomeWord outcome={props.record.outcome} />
            <Show when={props.record.opponent}>{(opponent) => <> {t("contre")} {opponent()}</>}</Show>
          </p>
          <p class="mt-1 text-muted">{formatKda(props.record)}, {props.record.creepScore} CS, {formatMinuteSecond(props.record.durationSec)}</p>
          <p class="mt-1 text-xs text-muted">{formatModeLabel(props.record.mode)}, {formatMatchDate(props.record.endedAtMs)}</p>
        </>
      )}
    </Portrait>
  );
}

export function FindingsSection(props: { readonly findings: readonly Finding[] }): JSX.Element {
  const shown = (): readonly Finding[] => props.findings.filter((finding) => !TOLD_ELSEWHERE.has(finding.kind));
  return (
    <For each={shown()}>
      {(finding) => (
        <section>
          <h2 class="text-lg font-semibold">{finding.text}</h2>
          <p class="mt-1 max-w-[72ch] text-muted">{finding.advice}</p>
        </section>
      )}
    </For>
  );
}

function purchaseTitle(purchases: readonly Purchase[]): string {
  const first = purchases[0];
  return first === undefined ? t("Aucun objet terminé") : `${t("Ton premier objet terminé est arrivé à")} ${formatMinuteSecond(first.sec)}`;
}

export function PurchasesSection(props: { readonly debrief: MatchDebrief }): JSX.Element {
  const purchases = (): readonly Purchase[] => props.debrief.record.timeline.purchases;
  const plan = (): Finding | undefined => props.debrief.findings.find((finding) => finding.kind === "purchases");
  return (
    <Show when={purchases().length > 0}>
      <section>
        <h2 class="text-lg font-semibold">{purchaseTitle(purchases())}</h2>
        <Show when={plan()}>{(finding) => <p class="mt-1 max-w-[72ch] text-muted">{finding().text}. {finding().advice}</p>}</Show>
        <ul class="mt-6 grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-x-4 gap-y-6">
          <For each={purchases()}>
            {(purchase) => (
              <li>
                <ItemIcon id={purchase.itemId} name={purchase.name} size={48} radius={4} />
                <span class="mt-2 block font-semibold">{formatMinuteSecond(purchase.sec)}</span>
                <span class="block leading-tight text-muted">{purchase.name}</span>
                <Show when={purchase.recommended === false}><span class="block text-xs text-warning">{t("hors plan")}</span></Show>
              </li>
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}

export function LessonSection(props: { readonly debrief: MatchDebrief; readonly summarizing: boolean; readonly onSummarize: () => void }): JSX.Element {
  return (
    <section>
      <Show
        when={props.debrief.record.lesson}
        fallback={
          <button type="button" class="font-semibold underline decoration-muted underline-offset-4 hover:decoration-base-content disabled:opacity-50" disabled={props.summarizing} onClick={() => { props.onSummarize(); }}>
            {props.summarizing ? t("Synthèse en cours…") : t("Demander une synthèse à l'IA (1 appel)")}
          </button>
        }
      >
        {(lesson) => <><h2 class="text-lg font-semibold">{t("Leçon de l'IA")}</h2><p class="mt-1 max-w-[72ch] text-muted">{lesson()}</p></>}
      </Show>
    </section>
  );
}
