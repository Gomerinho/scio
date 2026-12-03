import { For, type JSX } from "solid-js";

const SECTIONS: readonly (readonly [string, string])[] = [
  [
    "Or & menace",
    "Écart d'or équipé de ton équipe, puis face à ton vis-à-vis. Dessous, la menace n°1 cerclée de rouge avec ses deux alertes clés et le type de dégâts dominant. Le liseré coloré résume les dégâts ennemis (bleu AP, jaune AD, blanc brut). Au survol : l'or de chaque ennemi.",
  ],
  [
    "Objectifs",
    "N'affiche que ce qui arrive dans moins de 2 minutes, ou ce qui est déjà apparu (LIVE). Bleu sous 60 s, jaune sous 30 s, rouge sous 10 s. Le widget disparaît quand rien n'arrive. Un bip marque chaque palier si l'option est active.",
  ],
  [
    "Achats",
    "La page de build active et l'item à acheter, l'or qu'il te manque et ta progression ; « Back » liste ce que ton or permet d'acheter, surligné à la fontaine, et au survol tu vois la page complète, ses onglets et les autres items possibles (un clic change la cible).",
  ],
  [
    "Summoners ennemis",
    "Clique un sort quand l'ennemi l'utilise : le temps de recharge tient compte des Bottes de lucidité et du Savoir cosmique. Clic sur un sort en cours pour l'annuler. En mode interactif : clic droit pour annuler, molette pour corriger de ±10 s.",
  ],
  [
    "ARAM & Mayhem",
    "Bonus et malus d'équilibrage de ton champion, puis la note de chaque augment proposée. La meilleure est marquée, le bouton de relance indique les rerolls restants et passe en orange quand un reroll est conseillé.",
  ],
];

const MODES: readonly (readonly [string, string])[] = [
  ["Verrouillé", "survole un widget pour voir ses détails et cliquer sorts, items et augments sans quitter le jeu. L'overlay laisse toujours passer les clics vers le jeu : le clic gauche sur un widget survolé est relayé en plus, le clic droit n'est jamais intercepté."],
  ["Interactif", "déplie tous les widgets et permet de saisir une augment au clavier. Échap reverrouille."],
  ["Disposer", "pour déplacer, redimensionner, régler l'opacité ou masquer chaque widget."],
];

export function OverlayGuide(): JSX.Element {
  return (
    <details class="scio-panel text-[13px] leading-relaxed">
      <summary class="cursor-pointer px-4 py-2.5">
        <span class="scio-label">Lire l&apos;overlay</span>
        <span class="ml-3 text-xs text-muted">Chaque widget se lit d&apos;un coup d&apos;œil ; les détails apparaissent au survol ou en mode interactif.</span>
      </summary>
      <div class="grid gap-4 border-t border-line p-4 md:grid-cols-2 xl:grid-cols-3">
        <For each={SECTIONS}>
          {([title, body]) => (
            <section>
              <h3 class="font-semibold">{title}</h3>
              <p class="text-base-content/65">{body}</p>
            </section>
          )}
        </For>
        <section>
          <h3 class="font-semibold">Modes</h3>
          <ul class="mt-1 space-y-1 text-base-content/65">
            <For each={MODES}>
              {([mode, body]) => (
                <li>
                  <span class="font-semibold text-base-content/85">{mode}</span> : {body}
                </li>
              )}
            </For>
          </ul>
        </section>
      </div>
    </details>
  );
}
