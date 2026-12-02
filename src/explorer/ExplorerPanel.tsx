import { createResource, createSignal, For, Show, type JSX } from "solid-js";

import { BuildPageBoard } from "../shared/BuildPageBoard";
import { t } from "../shared/i18n";
import { MatchupNoteEditor } from "../shared/MatchupNote";
import { exploreChampion, type ExploreResult, type ExploreRole } from "./ipc-explorer";

interface ExploreRequest {
  readonly champion: string;
  readonly opponent: string | null;
  readonly role: ExploreRole;
}

const ROLES: readonly (readonly [ExploreRole, string])[] = [
  ["top", "Top"],
  ["jungle", "Jungle"],
  ["mid", "Mid"],
  ["bottom", "ADC"],
  ["support", "Support"],
  ["aram", "ARAM"],
];

function ExplorerForm(props: {
  readonly championNames: readonly string[];
  readonly onSubmit: (request: ExploreRequest) => void;
}): JSX.Element {
  const [champion, setChampion] = createSignal("");
  const [opponent, setOpponent] = createSignal("");
  const [role, setRole] = createSignal<ExploreRole>("mid");
  const submit = (): void => {
    const name = champion().trim();
    if (name.length > 0) {
      props.onSubmit({ champion: name, opponent: opponent().trim() || null, role: role() });
    }
  };
  return (
    <form class="flex flex-wrap items-end gap-2 p-4" onSubmit={(event) => { event.preventDefault(); submit(); }}>
      <datalist id="explorer-champions">
        <For each={props.championNames}>{(name) => <option value={name} />}</For>
      </datalist>
      <input class="input input-bordered input-sm flex-1" list="explorer-champions" aria-label={t("Champion")} placeholder={t("Champion")}
        value={champion()} onInput={(event) => { setChampion(event.currentTarget.value); }} />
      <input class="input input-bordered input-sm flex-1" list="explorer-champions" aria-label={t("Adversaire (optionnel)")} placeholder={t("Adversaire (optionnel)")}
        value={opponent()} onInput={(event) => { setOpponent(event.currentTarget.value); }} />
      <select class="select select-bordered select-sm" aria-label={t("Rôle")} value={role()}
        onChange={(event) => {
          const picked = event.currentTarget.value;
          setRole(ROLES.find(([id]) => id === picked)?.[0] ?? "mid");
        }}>
        <For each={ROLES}>{([id, label]) => <option value={id}>{label}</option>}</For>
      </select>
      <button type="submit" class="btn btn-primary btn-sm">{t("Explorer")}</button>
    </form>
  );
}

function ExploreResultView(props: { readonly result: ExploreResult }): JSX.Element {
  const [pageId, setPageId] = createSignal<string | null>(null);
  return (
    <div class="space-y-4 border-t border-line p-4">
      <BuildPageBoard pages={props.result.buildPages.slice(0, 3)} activeId={pageId()} onSelectPage={(id) => { setPageId(id); }} />
      <Show when={props.result.opponent}>
        {(opponent) => <MatchupNoteEditor champion={props.result.champion} opponent={opponent()} />}
      </Show>
    </div>
  );
}

export function ExplorerPanel(props: { readonly championNames: readonly string[] }): JSX.Element {
  const [request, setRequest] = createSignal<ExploreRequest | null>(null);
  const [result] = createResource(request, (req) => exploreChampion(req.champion, req.opponent, req.role));
  return (
    <div class="scio-panel">
      <header class="border-b border-line px-4 py-2.5">
        <h2 class="scio-label">{t("Explorateur de builds")}</h2>
        <p class="mt-1 text-xs text-muted">{t("Prépare un champion ou un matchup avant la sélection.")}</p>
      </header>
      <ExplorerForm championNames={props.championNames} onSubmit={(req) => { setRequest(req); }} />
      <Show when={result.error !== undefined}>
        <p role="alert" class="px-4 pb-4 text-sm text-error">{String(result.error)}</p>
      </Show>
      <Show when={result.loading}>
        <p role="status" class="px-4 pb-4 text-sm text-muted">{t("Chargement de la méta…")}</p>
      </Show>
      <Show when={!result.loading && result.error === undefined ? result() : undefined}>
        {(data) => <ExploreResultView result={data()} />}
      </Show>
    </div>
  );
}

export function IdleChampSelect(props: { readonly loading: boolean; readonly championNames: readonly string[] }): JSX.Element {
  return (
    <div class="space-y-4">
      <div class="scio-panel px-6 py-14 text-center">
        <h2 class="text-base font-semibold">
          {t(props.loading ? "Chargement de la partie" : "Pas de sélection des champions en cours")}
        </h2>
        <p class="mt-1 text-sm text-base-content/60">
          {t(props.loading
            ? "L'overlay s'affichera tout seul dès ton arrivée sur la carte."
            : "Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection.")}
        </p>
      </div>
      <Show when={!props.loading}>
        <ExplorerPanel championNames={props.championNames} />
      </Show>
    </div>
  );
}
