import { For, Show, type JSX } from "solid-js";

import type { ChampSelectState, DraftPick } from "../shared/types";

interface ChampSelectViewProps {
  readonly state: ChampSelectState | null;
  readonly onImportRunes: () => void;
}

interface DraftTeamColumnProps {
  readonly title: string;
  readonly accentClass: string;
  readonly picks: readonly DraftPick[];
  readonly highlightChampion: string;
}

function DraftTeamColumn(props: DraftTeamColumnProps): JSX.Element {
  return (
    <div class="rounded-box bg-base-100 p-3 border border-base-300">
      <p class={`mb-2 text-xs font-semibold uppercase ${props.accentClass}`}>{props.title}</p>
      <ul class="space-y-1.5 text-sm">
        <For each={props.picks}>
          {(pick) => (
            <li
              class="flex items-center justify-between rounded px-2 py-1"
              classList={{
                "bg-primary/15 font-semibold": pick.isLocalPlayer,
                "bg-error/15 font-semibold":
                  !pick.isLocalPlayer && pick.champion === props.highlightChampion,
              }}
            >
              <span>{pick.champion}</span>
              <span class="text-xs text-base-content/60">{pick.role}</span>
            </li>
          )}
        </For>
      </ul>
    </div>
  );
}

interface RuneCardProps {
  readonly state: ChampSelectState;
  readonly onImportRunes: () => void;
}

function RuneCard(props: RuneCardProps): JSX.Element {
  return (
    <div class="card bg-base-200 border border-base-300">
      <div class="card-body justify-between gap-4 p-4">
        <div class="space-y-2">
          <p class="text-xs uppercase tracking-wider text-base-content/60">Runes du matchup</p>
          <p class="text-sm font-semibold">{props.state.runePageName}</p>
          <p class="text-xs text-base-content/65">
            Import déclenché uniquement sur clic explicite (conforme Riot/Vanguard).
          </p>
        </div>

        <button
          type="button"
          class="btn btn-sm"
          classList={{
            "btn-success": props.state.runesImported,
            "btn-primary": !props.state.runesImported,
          }}
          onClick={() => {
            props.onImportRunes();
          }}
        >
          {props.state.runesImported ? "Runes importées" : "Importer les runes (1 clic)"}
        </button>
      </div>
    </div>
  );
}

export function ChampSelectView(props: ChampSelectViewProps): JSX.Element {
  return (
    <Show
      when={props.state}
      fallback={
        <div class="card bg-base-200 border border-base-300">
          <div class="card-body py-10 text-center">
            <h2 class="text-base font-semibold">En attente d&apos;une sélection de champion</h2>
            <p class="text-sm text-base-content/65">
              Lancez une draft ou activez le scénario Champ Select dans la barre debug.
            </p>
          </div>
        </div>
      }
    >
      {(cs) => (
        <div class="grid gap-4 lg:grid-cols-3">
          <div class="card bg-base-200 border border-base-300 lg:col-span-2">
            <div class="card-body gap-4 p-4">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <p class="text-xs uppercase tracking-wider text-base-content/60">
                    Matchup détecté • {cs().assignedRole}
                  </p>
                  <h2 class="text-lg font-semibold">
                    {cs().localChampion} <span class="text-base-content/50">vs</span>{" "}
                    <span class="text-error">{cs().detectedOpponent}</span>
                  </h2>
                </div>
                <div class="flex flex-wrap gap-1.5">
                  <For each={cs().bans}>
                    {(ban) => <span class="badge badge-outline badge-sm">Ban {ban}</span>}
                  </For>
                </div>
              </div>

              <div class="grid gap-3 sm:grid-cols-2">
                <DraftTeamColumn
                  title="Alliés"
                  accentClass="text-info"
                  picks={cs().allies}
                  highlightChampion=""
                />
                <DraftTeamColumn
                  title="Ennemis"
                  accentClass="text-error"
                  picks={cs().enemies}
                  highlightChampion={cs().detectedOpponent}
                />
              </div>
            </div>
          </div>

          <RuneCard state={cs()} onImportRunes={props.onImportRunes} />
        </div>
      )}
    </Show>
  );
}
