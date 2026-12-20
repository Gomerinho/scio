import { createSignal, For, onCleanup, onMount, Show, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import type { Badge, BadgeKind, EloBracket, GameMode, RankBadges, RankTier } from "../shared/types";

const RANK_LABELS: Readonly<Record<RankTier, string>> = {
  iron: "Fer", bronze: "Bronze", silver: "Argent", gold: "Or", platinum: "Platine", emerald: "Émeraude", diamond: "Diamant",
};
const RANK_TEXT: Readonly<Record<RankTier, string>> = {
  iron: "text-rank-iron", bronze: "text-rank-bronze", silver: "text-rank-silver", gold: "text-rank-gold",
  platinum: "text-rank-platinum", emerald: "text-rank-emerald", diamond: "text-rank-diamond",
};
const RANK_FROM_ELO: Readonly<Record<EloBracket, RankTier>> = { emeraldPlus: "emerald", gold: "gold", allRanks: "platinum" };
const CRACK = "M48.5 13.5l-3.6 4.4 2.2 1.3-3.4 4.2";

function teeth(chipped: boolean): string {
  const points = Array.from({ length: 72 }, (_, i) => i)
    .filter((i) => !chipped || i * 5 <= 18 || i * 5 >= 74)
    .map((i) => {
      const r = i % 2 === 0 ? 30.5 : 28.4;
      const a = ((i * 5 - 90) * Math.PI) / 180;
      return `${(32 + r * Math.cos(a)).toFixed(2)},${(32 + r * Math.sin(a)).toFixed(2)}`;
    });
  return `M${points.join("L")}${chipped ? "" : "Z"}`;
}

const WHOLE_TEETH = teeth(false);
const CHIPPED_TEETH = teeth(true);

function Sword(props: { readonly angle: number }): JSX.Element {
  return (
    <g transform={`rotate(${String(props.angle)} 12 12)`}>
      <path d="M10.5 3.2 12 1.2l1.5 2V14.6h-3zM7.6 14.6h8.8v2H7.6zM11.1 16.6h1.8v3.2h-1.8zM12 19.6l1.5 1.5-1.5 1.5-1.5-1.5z" />
    </g>
  );
}

const GLYPHS: Readonly<Record<BadgeKind, () => JSX.Element>> = {
  farm: () => <path d="M12 1.8 17.6 10.4 15.8 12.6 12 9.8 8.2 12.6 6.4 10.4zM12 12.6 16.8 15.8 12 22.4 7.2 15.8z" />,
  kda: () => <g transform="translate(12 12) scale(1.18) translate(-12 -12)"><Sword angle={45} /><Sword angle={-45} /></g>,
  vision: () => (
    <>
      <path fill-rule="evenodd" d="M1.6 12C4.3 7.2 7.9 4.9 12 4.9s7.7 2.3 10.4 7.1c-2.7 4.8-6.3 7.1-10.4 7.1S4.3 16.8 1.6 12zM12 7.6a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 1 0 0-8.8z" />
      <circle cx="12" cy="12" r="2.3" />
    </>
  ),
  lane: () => (
    <>
      <path d="M3 3h11.2l-3 3H6v5.2l-3 3zM21 21H9.8l3-3H18v-5.2l3-3z" opacity=".45" />
      <path d="M17.4 3H21v3.6L6.6 21H3v-3.6z" />
    </>
  ),
  teamfight: () => (
    <>
      <path d="M12 9.4 8.4 5.6h2.4V2.4h2.4v3.2h2.4zM12 14.6l3.6 3.8h-2.4v3.2h-2.4v-3.2H8.4zM9.4 12 5.6 15.6v-2.4H2.4v-2.4h3.2V8.4zM14.6 12l3.8-3.6v2.4h3.2v2.4h-3.2v2.4z" />
      <circle cx="12" cy="12" r="1.5" />
    </>
  ),
  damage: () => (
    <>
      <path d="M12 1.6 13.9 10.1 22.4 12 13.9 13.9 12 22.4 10.1 13.9 1.6 12 10.1 10.1z" />
      <path d="M17.8 4.6l-2.6 4.6-.8-.8zM6.2 19.4l2.6-4.6.8.8z" opacity=".6" />
    </>
  ),
};

function strength(badge: Badge): number {
  if (badge.good) {
    if (badge.ratioPct >= 200) { return 3; }
    return badge.ratioPct >= 150 ? 2 : 1;
  }
  if (badge.ratioPct <= 55) { return 3; }
  return badge.ratioPct <= 75 ? 2 : 1;
}

function Seal(props: { readonly badge: Badge; readonly size: number }): JSX.Element {
  const small = (): boolean => props.size < 48;
  const glyph = (): number => props.size * (small() ? 0.5 : 0.44);
  const inset = (): number => (props.size - glyph()) / 2;
  const starXs = (): readonly number[] => {
    const count = strength(props.badge);
    return Array.from({ length: count }, (_, i) => 32 + (i - (count - 1) / 2) * 5.6);
  };
  return (
    <span class={`relative inline-block shrink-0 -rotate-7 ${RANK_TEXT[props.badge.reached]}`} style={{ width: `${String(props.size)}px`, height: `${String(props.size)}px` }} aria-hidden="true">
      <svg viewBox="0 0 64 64" class="absolute inset-0 size-full fill-none stroke-current" stroke-linejoin="round">
        <path d={props.badge.good ? WHOLE_TEETH : CHIPPED_TEETH} classList={{ "fill-current/10": props.badge.good }} stroke-width="1.3" />
        <Show when={!props.badge.good}><path d={CRACK} stroke-width="1.2" stroke-linecap="round" /></Show>
        <circle cx="32" cy="32" r="25" stroke-width={small() ? 1.4 : 1.1} stroke-dasharray={props.badge.good ? "none" : "3 2.4"} />
        <Show when={!small()}>
          <For each={starXs()}>{(x) => <path class="fill-current stroke-none" d={`M${x.toFixed(1)},48.3l.7,1.5 1.6.2-1.2 1.1.3 1.6-1.4-.8-1.4.8.3-1.6-1.2-1.1 1.6-.2z`} />}</For>
        </Show>
      </svg>
      <svg viewBox="0 0 24 24" class="absolute rotate-7 fill-current" style={{ width: `${String(glyph())}px`, height: `${String(glyph())}px`, left: `${String(inset())}px`, top: `${String(inset() - (small() ? 0 : props.size * 0.04))}px` }}>
        {GLYPHS[props.badge.kind]()}
      </svg>
    </span>
  );
}

function BulletChip(props: { readonly badge: Badge; readonly open: boolean; readonly onToggle: () => void }): JSX.Element {
  const fill = (): number => Math.min(100, Math.max(2, props.badge.ratioPct / 2));
  return (
    <button
      type="button"
      aria-expanded={props.open}
      title={`${props.badge.title}, ${props.badge.detail}`}
      class="flex w-28 flex-col gap-2 rounded-lg px-2 py-2 text-left transition-colors"
      classList={{ "bg-base-200": props.open, "hover:bg-base-200": !props.open }}
      onClick={() => { props.onToggle(); }}
    >
      <span class="flex items-baseline justify-between gap-2 text-[12px] whitespace-nowrap">
        <span class="text-muted">{props.badge.label}</span>
        <span class="tabular-nums text-base-content">{props.badge.value}</span>
      </span>
      <span class="relative block h-1.5 w-full rounded-full bg-base-300" aria-hidden="true">
        <span class="absolute inset-y-0 left-0 rounded-full" classList={{ "bg-base-content/70": props.badge.good, "bg-base-content/30": !props.badge.good }} style={{ width: `${String(fill())}%` }} />
        <span class="absolute -top-1 left-1/2 h-3.5 w-px bg-base-content" />
      </span>
    </button>
  );
}

function EmblemChip(props: { readonly badge: Badge; readonly open: boolean; readonly onToggle: () => void }): JSX.Element {
  return (
    <button
      type="button"
      aria-expanded={props.open}
      title={`${props.badge.title}, ${t("niveau")} ${RANK_LABELS[props.badge.reached]}`}
      class="flex items-center gap-2 rounded-[10px] border py-[5px] pr-2.5 pl-[5px] text-left transition-colors"
      classList={{ "border-frame bg-base-200": props.open, "border-transparent hover:bg-base-200": !props.open }}
      onClick={() => { props.onToggle(); }}
    >
      <Seal badge={props.badge} size={36} />
      <span>
        <span class="block text-[12.5px] font-semibold whitespace-nowrap">{props.badge.label}</span>
        <span class={`block text-[11.5px] whitespace-nowrap tabular-nums ${RANK_TEXT[props.badge.reached]}`}>{props.badge.value}</span>
      </span>
    </button>
  );
}

function EmblemDetail(props: { readonly badge: Badge; readonly onClose: () => void }): JSX.Element {
  const onKey = (event: { readonly key: string }): void => { if (event.key === "Escape") { props.onClose(); } };
  onMount(() => { document.addEventListener("keydown", onKey); onCleanup(() => { document.removeEventListener("keydown", onKey); }); });
  const pos = (): number => Math.min(97, Math.max(3, props.badge.ratioPct / 2));
  return (
    <div class="mt-2.5 flex items-start gap-4 rounded-[10px] border border-line bg-panel px-3.5 py-3">
      <Seal badge={props.badge} size={76} />
      <div class="min-w-0 flex-1 pt-1">
        <div class="flex items-center gap-2.5">
          <span class="text-[14px] font-medium">{props.badge.title}</span>
          <span class="text-[12px] tabular-nums text-base-content/70">{props.badge.value}</span>
          <span class={`text-[12px] font-medium ${RANK_TEXT[props.badge.reached]}`}>{t("niveau")} {RANK_LABELS[props.badge.reached]}</span>
          <span class="flex-1" />
          <button type="button" class="btn btn-ghost btn-xs btn-square" aria-label={t("Fermer")} onClick={() => { props.onClose(); }}><Icon name="close" size={13} /></button>
        </div>
        <p class="mt-0.5 text-[12px] tabular-nums text-base-content/70">{props.badge.detail}</p>
        <span class="relative mt-2 block h-3 w-full" aria-hidden="true">
          <span class="absolute inset-x-0 top-[5px] h-0.5 rounded-[1px] bg-base-300" />
          <span class="absolute top-px left-1/2 h-2.5 w-px bg-muted" />
          <span class={`absolute top-0.5 h-2 w-2 rounded-full bg-current ${RANK_TEXT[props.badge.reached]}`} style={{ left: `calc(${String(pos())}% - 4px)` }} />
        </span>
        <Show when={props.badge.advice}>{(advice) => <p class="mt-2 text-[14px] text-base-content">{advice()}</p>}</Show>
      </div>
    </div>
  );
}

let rememberedRank: RankTier | null = null;

export function LevelEmblems(props: { readonly levels: readonly RankBadges[]; readonly mode: GameMode; readonly elo: EloBracket; readonly compact?: boolean }): JSX.Element {
  const [chosen, setChosen] = createSignal<RankTier | null>(rememberedRank);
  const rank = (): RankTier => chosen() ?? RANK_FROM_ELO[props.elo];
  const [open, setOpen] = createSignal<BadgeKind | null>(null);
  const aram = (): boolean => props.mode === "aram" || props.mode === "aramMayhem";
  const badges = (): readonly Badge[] => props.levels.find((level) => level.rank === rank())?.badges ?? [];
  const good = (): readonly Badge[] => badges().filter((badge) => badge.good);
  const bad = (): readonly Badge[] => badges().filter((badge) => !badge.good);
  const opened = (): Badge | undefined => badges().find((badge) => badge.kind === open());
  const pickRank = (value: string): void => {
    const next = props.levels.find((level) => level.rank === value)?.rank ?? rank();
    rememberedRank = next;
    setChosen(next);
  };
  const toggle = (badge: Badge): void => { setOpen(open() === badge.kind ? null : badge.kind); };
  const chip = (badge: Badge): JSX.Element => (
    <EmblemChip badge={badge} open={open() === badge.kind} onToggle={() => { toggle(badge); }} />
  );
  const rankPicker = (): JSX.Element => (
    <label class="relative inline-flex items-center gap-1 text-[12px] font-medium text-muted hover:text-base-content has-focus-visible:outline-2 has-focus-visible:outline-base-content">
      vs <span class="text-base-content">{RANK_LABELS[rank()]}</span>
      <Icon name="chevronDown" size={12} />
      <select class="absolute inset-0 cursor-pointer appearance-none opacity-0" aria-label={t("Rang de comparaison")} title={t("Changer le rang de comparaison")} value={rank()} onChange={(event) => { pickRank(event.currentTarget.value); }}>
        <For each={props.levels}>{(level) => <option value={level.rank}>{RANK_LABELS[level.rank]}</option>}</For>
      </select>
    </label>
  );
  return (
    <Show when={badges().length > 0}>
      <section>
        <Show
          when={props.compact === true}
          fallback={
            <>
              <div class="mb-2.5 flex items-baseline gap-2.5">
                <h3 class="font-display text-[15px] font-bold">{t("Face à ton niveau")}</h3>
                <Show when={!aram()} fallback={<span class="text-[11.5px] text-muted">{t("comparé à ta partie")}</span>}>{rankPicker()}</Show>
              </div>
              <div class="flex flex-wrap items-center gap-1">
                <For each={good()}>{chip}</For>
                <Show when={good().length > 0 && bad().length > 0}><span class="mx-1.5 h-9 w-px bg-line" /></Show>
                <For each={bad()}>{chip}</For>
              </div>
            </>
          }
        >
          <div class="-mx-2 flex flex-wrap items-center gap-2">
            <For each={[...good(), ...bad()]}>{(badge) => <BulletChip badge={badge} open={open() === badge.kind} onToggle={() => { toggle(badge); }} />}</For>
            <Show when={!aram()}><span class="ml-auto px-2">{rankPicker()}</span></Show>
          </div>
        </Show>
        <Show when={opened()}>{(badge) => <EmblemDetail badge={badge()} onClose={() => { setOpen(null); }} />}</Show>
      </section>
    </Show>
  );
}
