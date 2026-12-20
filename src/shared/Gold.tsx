import { Show, type JSX } from "solid-js";

import { goldDiffTone } from "./format";
import { t } from "./i18n";

export type GoldRole = "balance" | "price" | "missing" | "diff";

const COMPACT_FROM = 10_000;
const LOCALE = "fr-FR";
const FORMATS = {
  plain: new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 0 }),
  compact: new Intl.NumberFormat(LOCALE, { notation: "compact", maximumFractionDigits: 1 }),
  plainSigned: new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 0, signDisplay: "exceptZero" }),
  compactSigned: new Intl.NumberFormat(LOCALE, { notation: "compact", maximumFractionDigits: 1, signDisplay: "exceptZero" }),
} as const;

export function formatGoldAmount(raw: number, signed: boolean): string {
  const amount = Number.isFinite(raw) ? Math.round(raw) : 0;
  const compact = Math.abs(amount) >= COMPACT_FROM;
  const key: keyof typeof FORMATS = `${compact ? "compact" : "plain"}${signed ? "Signed" : ""}`;
  return FORMATS[key].format(signed ? amount : Math.abs(amount)).replace("-", "\u2212");
}

const ROLE_CLASS: Readonly<Record<Exclude<GoldRole, "diff">, string>> = {
  balance: "rounded-[4px] bg-gold/15 px-[3px] text-gold",
  price: "text-base-content",
  missing: "text-gold",
};

function Coin(props: { readonly hollow: boolean }): JSX.Element {
  return (
    <svg viewBox="0 0 16 16" class="size-[0.75em] shrink-0 text-gold" aria-hidden="true">
      <Show
        when={props.hollow}
        fallback={
          <>
            <circle cx="8" cy="8" r="7.2" fill="currentColor" />
            <circle cx="8" cy="8" r="4.4" fill="none" stroke="rgb(0 0 0 / 0.32)" stroke-width="1.4" />
          </>
        }
      >
        <circle cx="8" cy="8" r="6.4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-dasharray="2.5 1.9" />
      </Show>
    </svg>
  );
}

export function Gold(props: { readonly amount: number; readonly role: GoldRole; readonly tone?: string; readonly class?: string }): JSX.Element {
  const tone = (): string => props.tone ?? (props.role === "diff" ? goldDiffTone(props.amount) : ROLE_CLASS[props.role]);
  return (
    <span class={`inline-flex items-center gap-[0.2em] whitespace-nowrap tabular-nums ${tone()} ${props.class ?? ""}`}>
      {formatGoldAmount(props.amount, props.role === "diff")}
      <Coin hollow={props.role === "missing"} />
      <span class="sr-only">{t("or")}</span>
    </span>
  );
}
