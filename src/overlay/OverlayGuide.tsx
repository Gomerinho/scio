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
    "L'item que tu construis, l'or qu'il te manque et ta progression. « Back » liste ce que ton or actuel permet d'acheter tout de suite, surligné à la fontaine. Au survol : l'ordre des composants et les autres items possibles (un clic change la cible).",
  ],
  [
    "Summoners ennemis",
    "Clique un sort quand l'ennemi l'utilise : le temps de recharge tient compte des Bottes de lucidité et du Savoir cosmique. Clic droit pour annuler, molette pour corriger de ±10 s.",
  ],
  [
    "ARAM & Mayhem",
    "Bonus et malus d'équilibrage de ton champion, puis la note de chaque augment proposée. La meilleure est marquée, le bouton ↻ indique les rerolls restants et passe en orange quand un reroll est conseillé.",
  ],
];

const MODES: readonly (readonly [string, string])[] = [
  ["Verrouillé", "les clics traversent l'overlay vers le jeu."],
  ["Interactif", "pour cliquer les sorts, choisir une cible d'item ou une augment. Échap reverrouille."],
  ["Disposer", "pour déplacer, redimensionner, régler l'opacité ou masquer chaque widget."],
];

export function OverlayGuide(): JSX.Element {
  return (
    <aside class="scio-panel space-y-4 p-4 text-[13px] leading-relaxed">
      <div>
        <h2 class="scio-label">Lire l&apos;overlay</h2>
        <p class="mt-1 text-base-content/60">
          En jeu, chaque widget se lit d&apos;un coup d&apos;œil. Les détails apparaissent au survol ou en mode interactif.
        </p>
      </div>
      <For each={SECTIONS}>
        {([title, body]) => (
          <section>
            <h3 class="font-semibold">{title}</h3>
            <p class="text-base-content/65">{body}</p>
          </section>
        )}
      </For>
      <section class="border-t border-line pt-3">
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
    </aside>
  );
}
