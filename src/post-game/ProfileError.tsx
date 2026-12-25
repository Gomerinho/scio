import { Match, Switch, type JSX } from "solid-js";

import { t } from "../shared/i18n";
import { errorMessage } from "../shared/store-effects";
import { LoadFailed, StateCard, type Preview } from "./StateCard";

export type ProfileFailure = "closed" | "unknownPlayer" | "unreadable";

export function failureOf(error: unknown): ProfileFailure {
  const message = errorMessage(error);
  if (message.includes("client LoL")) { return "closed"; }
  return message.includes("introuvable") ? "unknownPlayer" : "unreadable";
}

const PROFILE_PREVIEWS: readonly Preview[] = [
  { title: "Son rang", detail: "Solo/Duo et Flex, avec ses LP et son taux de victoire." },
  { title: "Ses 20 dernières parties", detail: "Le champion, le résultat et le KDA de chacune." },
];

export function ProfileError(props: { readonly failure: ProfileFailure; readonly target: string | null; readonly clientOpen: boolean; readonly onRetry: () => void }): JSX.Element {
  return (
    <Switch fallback={<LoadFailed title={t("Ce profil n'a pas pu être lu")} onRetry={props.onRetry} />}>
      <Match when={props.failure === "closed" && props.clientOpen}>
        <LoadFailed title={t("Le client LoL n'est pas encore prêt")} onRetry={props.onRetry} />
      </Match>
      <Match when={props.failure === "closed"}>
        <StateCard title={t("Ouvre le client LoL pour lire les profils")} previews={PROFILE_PREVIEWS.map(({ title, detail }) => ({ title: t(title), detail: t(detail) }))}>
          {() => <p class="mt-6 border-t border-line pt-6 text-muted">{t("Le profil s'affiche dès que tu es connecté.")}</p>}
        </StateCard>
      </Match>
      <Match when={props.failure === "unknownPlayer"}>
        <StateCard title={`${t("Aucun joueur ne s'appelle")} ${props.target ?? ""}`}>
          {() => <p class="mt-2 text-muted">{t("Vérifie le tag après le #. Le joueur doit être sur le même serveur que toi.")}</p>}
        </StateCard>
      </Match>
    </Switch>
  );
}
