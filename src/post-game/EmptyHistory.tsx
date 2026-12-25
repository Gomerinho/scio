import { createSignal, Show, type JSX } from "solid-js";

import { Icon } from "../shared/Icon";
import { t } from "../shared/i18n";
import type { Memory } from "../shared/memory";
import type { AppPhase } from "../shared/types";
import { StateCard, type Preview } from "./StateCard";

const DEBRIEF_PREVIEWS: readonly Preview[] = [
  { title: "Le tournant de la partie", detail: "Le moment où l'écart d'équipement se creuse, et ce qui l'a causé." },
  { title: "Ton niveau", detail: "Tes chiffres comparés à la médiane du rang de ton choix." },
  { title: "Tes achats", detail: "La minute de chaque objet terminé, et ceux hors plan." },
];

const PROGRESS_PREVIEWS: readonly Preview[] = [
  { title: "Tes champions, du plus sûr au moins sûr", detail: "Un taux de victoire dès 5 parties sur le même champion." },
  { title: "Ton adversaire le plus dur", detail: "Dès 3 parties enregistrées par Scio contre lui." },
  { title: "L'effet du plan Scio", detail: "Tes victoires avec et sans le build conseillé." },
];

const translated = (previews: readonly Preview[]): readonly Preview[] => previews.map(({ title, detail }) => ({ title: t(title), detail: t(detail) }));

function Requirement(props: { readonly done: boolean; readonly text: string }): JSX.Element {
  return (
    <li class="flex items-center gap-3" classList={{ "text-muted": props.done }}>
      <Show when={props.done} fallback={<span class="mx-px size-4 shrink-0 rounded-full border-2 border-muted" />}>
        <Icon name="check" size={18} class="text-success" />
      </Show>
      {props.text}
    </li>
  );
}

export function EmptyGames(props: { readonly phase: AppPhase }): JSX.Element {
  return (
    <StateCard title={props.phase === "inGame" ? t("Ton premier débrief arrive à la fin de cette partie") : t("Ton premier débrief arrive après ta prochaine partie")} previews={translated(DEBRIEF_PREVIEWS)}>
      {() => (
        <ul class="mt-6 space-y-2 border-t border-line pt-6">
          <Requirement done={props.phase !== "idle"} text={props.phase === "idle" ? t("Ouvre le client LoL") : t("Client LoL détecté")} />
          <Requirement done={props.phase === "inGame"} text={props.phase === "inGame" ? t("Partie en cours") : t("Joue une partie avec Scio ouvert")} />
        </ul>
      )}
    </StateCard>
  );
}

export function ImportGames(props: { readonly memory: Memory; readonly clientOpen: boolean; readonly main?: boolean }): JSX.Element {
  const [status, setStatus] = createSignal<"idle" | "busy" | "done" | "failed">("idle");
  const run = async (): Promise<void> => {
    setStatus("busy");
    try { await props.memory.importHistory(); setStatus("done"); } catch { setStatus("failed"); }
  };
  const note = (): string => {
    if (!props.clientOpen) { return t("Ouvre le client LoL pour importer tes parties."); }
    if (status() === "failed") { return t("Le client LoL n'a pas donné ton historique. Vérifie que tu y es connecté."); }
    return status() === "done" ? t("Import terminé, le client LoL n'a pas d'autre partie.") : t("Victoires et défaites seulement, sans débrief.");
  };
  return (
    <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
      <button
        type="button" disabled={!props.clientOpen || status() === "busy"} onClick={() => { void run(); }}
        class={props.main === true ? "scio-cta" : "h-9 rounded-sm bg-base-300 px-4 font-semibold enabled:hover:bg-frame disabled:opacity-50"}
      >
        {status() === "busy" ? t("Import en cours…") : t("Importer mes dernières parties")}
      </button>
      <p class="text-muted" role="status">{note()}</p>
    </div>
  );
}

export function EmptyProgress(props: { readonly memory: Memory; readonly clientOpen: boolean }): JSX.Element {
  return (
    <StateCard title={t("Vois avec quels champions tu gagnes")} previews={translated(PROGRESS_PREVIEWS)}>
      {() => <div class="mt-6 border-t border-line pt-6"><ImportGames memory={props.memory} clientOpen={props.clientOpen} main /></div>}
    </StateCard>
  );
}
