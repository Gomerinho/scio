import { createSignal, For, Show, type JSX } from "solid-js";

import { formatWinRate } from "../shared/format";
import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import type { ResolvedCounter } from "../shared/meta-types";
import { normalizeKey } from "../shared/runes";
import { SegmentedControl } from "../shared/SegmentedControl";
import { counterList, type CounterList } from "./champions-model";

const GRID_SIZE = 8;

export function CardShell(props: { readonly children: () => JSX.Element }): JSX.Element {
  return <section class="flex min-w-0 flex-col border-l border-line py-3.5 pr-5 pl-[22px]">{props.children()}</section>;
}

function Face(props: {
  readonly entry: ResolvedCounter;
  readonly list: CounterList;
  readonly selected: boolean;
  readonly noted: boolean;
  readonly onClick: () => void;
}): JSX.Element {
  return (
    <button
      type="button"
      class="relative flex min-w-0 flex-col items-center gap-[5px] rounded-xl py-1.5 hover:bg-panel"
      classList={{ "bg-base-300! ring-1 ring-frame ring-inset": props.selected }}
      aria-pressed={props.selected}
      onClick={() => { props.onClick(); }}
    >
      <GameIcon src={championIconUrl(props.entry.championName)} label={props.entry.championName} size={38} round />
      <b class="text-[12.5px] font-bold tabular-nums" classList={{ "text-error": props.list === "hard", "text-success": props.list === "easy" }}>
        {formatWinRate(props.entry.winRate)}
      </b>
      <span class="w-full truncate text-center text-[11.5px] text-base-content/70">{props.entry.championName}</span>
      <Show when={props.noted}>
        <span class="absolute top-1.5 right-2.5 text-muted" title={t("Tu as une note")}>
          <Icon name="note" size={12} />
        </span>
      </Show>
    </button>
  );
}

export function MatchupCard(props: {
  readonly matchups: readonly ResolvedCounter[];
  readonly selected: string | null;
  readonly noted: readonly string[];
  readonly onPick: (name: string | null) => void;
  readonly onOpenAll: () => void;
}): JSX.Element {
  const [list, setList] = createSignal<CounterList>("hard");
  const faces = (): readonly ResolvedCounter[] => counterList(props.matchups, list()).slice(0, GRID_SIZE);
  return (
    <CardShell>
      {() => (<>
      <div class="mb-2 flex min-h-8 items-center gap-2.5">
        <SegmentedControl
          dense
          ariaLabel={t("Matchups")}
          value={list()}
          segments={[
            { id: "hard", label: t("Le contrent") },
            { id: "easy", label: t("Il domine") },
          ]}
          onChange={(next) => { setList(next); }}
        />
        <span class="flex-1" />
        <button type="button" class="shrink-0 text-xs font-semibold whitespace-nowrap text-base-content/70 hover:text-base-content" onClick={() => { props.onOpenAll(); }}>
          <span class="max-[999px]:hidden">{t("Les")} {props.matchups.length} {t("matchups")} ›</span>
          <span class="min-[1000px]:hidden">{t("Tout")} ›</span>
        </button>
      </div>
      <Show when={faces().length > 0} fallback={<p class="text-xs text-muted">{t("Pas assez de parties pour classer les matchups.")}</p>}>
        <div class="mt-1 grid grid-cols-4 gap-x-2 gap-y-3">
          <For each={faces()}>
            {(entry) => (
              <Face
                entry={entry}
                list={list()}
                selected={entry.championName === props.selected}
                noted={props.noted.includes(normalizeKey(entry.championName))}
                onClick={() => { props.onPick(entry.championName === props.selected ? null : entry.championName); }}
              />
            )}
          </For>
        </div>
      </Show>
      </>)}
    </CardShell>
  );
}
