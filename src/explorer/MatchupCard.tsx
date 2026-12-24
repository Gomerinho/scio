import { createSignal, For, Show, type JSX } from "solid-js";

import { GameIcon } from "../shared/GameIcon";
import { t } from "../shared/i18n";
import { Icon } from "../shared/Icon";
import { championIconUrl } from "../shared/icons";
import type { ResolvedCounter } from "../shared/meta-types";
import { normalizeKey } from "../shared/runes";
import { SegmentedControl } from "../shared/SegmentedControl";
import { counterList, type CounterList } from "./champions-model";
import { DuelRate } from "./OpponentPicker";

const GRID_SIZE = 8;

function Face(props: {
  readonly entry: ResolvedCounter;
  readonly base: number;
  readonly selected: boolean;
  readonly noted: boolean;
  readonly onClick: () => void;
}): JSX.Element {
  return (
    <button
      type="button" class="relative flex min-w-0 flex-col items-center gap-1 rounded-sm py-2 hover:bg-panel" classList={{ "bg-base-300!": props.selected }}
      aria-pressed={props.selected} onClick={() => { props.onClick(); }}
    >
      <GameIcon src={championIconUrl(props.entry.championName)} label={props.entry.championName} size={48} round />
      <span class="mt-1 w-full truncate text-center">{props.entry.championName}</span>
      <span class="text-xs"><DuelRate entry={props.entry} base={props.base} /></span>
      <Show when={props.noted}><span class="absolute top-1 right-1 text-muted" title={t("Tu as une note")}><Icon name="note" size={14} /></span></Show>
    </button>
  );
}

export function MatchupCard(props: {
  readonly matchups: readonly ResolvedCounter[];
  readonly base: number;
  readonly selected: string | null;
  readonly noted: readonly string[];
  readonly onPick: (name: string | null) => void;
  readonly onOpenAll: () => void;
}): JSX.Element {
  const [list, setList] = createSignal<CounterList>("hard");
  const faces = (): readonly ResolvedCounter[] => counterList(props.matchups, list()).slice(0, GRID_SIZE);
  const title = (): string => {
    const first = faces()[0]?.championName;
    if (first === undefined) { return t("Matchups"); }
    return list() === "hard" ? `${first} ${t("est son pire adversaire")}` : `${first} ${t("est son adversaire le plus facile")}`;
  };
  return (
    <section class="@container">
      <div class="flex flex-wrap items-center gap-3">
        <h2 class="mr-auto text-lg font-semibold">{title()}</h2>
        <SegmentedControl
          ariaLabel={t("Matchups")} value={list()} segments={[{ id: "hard", label: t("Le contrent") }, { id: "easy", label: t("Il domine") }]}
          onChange={(next) => { setList(next); }}
        />
      </div>
      <Show when={faces().length > 0} fallback={<p class="mt-1 text-muted">{t("Pas assez de parties pour classer les matchups.")}</p>}>
        <p class="mt-1 text-muted">{t("Clique un adversaire pour adapter le build.")}</p>
        <div class="mt-4 grid grid-cols-4 gap-1 @min-[600px]:grid-cols-8">
          <For each={faces()}>
            {(entry) => (
              <Face
                entry={entry} base={props.base} selected={entry.championName === props.selected} noted={props.noted.includes(normalizeKey(entry.championName))}
                onClick={() => { props.onPick(entry.championName === props.selected ? null : entry.championName); }}
              />
            )}
          </For>
        </div>
        <button type="button" class="mt-3 font-semibold underline decoration-muted underline-offset-4 hover:decoration-base-content" onClick={() => { props.onOpenAll(); }}>
          {t("Voir les")} {props.matchups.length} {t("matchups")}
        </button>
      </Show>
    </section>
  );
}
