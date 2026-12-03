# Carte de vérification Scio

Source maintenue pour vérifier le comportement visible de Scio. Lire cet index, puis suivre le fichier de la fonctionnalité.

## Baseline preconditions

- `V=.claude/skills/verify-scio/scripts/scio-verify.mjs`, depuis la racine du dépôt.
- `$V launch` a répondu `prête` et `$V doctor` n'affiche aucun `FAIL`.
- `HOME` jetable vide, source Mock, scénario `Veille`.
- Ne jamais piloter une instance que ce run n'a pas lancée.

## Driving conventions

- Chaque recette part de la baseline : `$V cleanup` puis `$V launch` entre deux fichiers.
- Les commandes sont littérales et s'exécutent dans l'ordre.
- `$V press Control+<1-6>` ouvre la page du rail de même rang (raccourci local à la fenêtre `main`) ; `$V hotkey` reste réservé aux raccourcis globaux.
- Les nombres affichés viennent du catalogue du patch synchronisé en ligne ; hors ligne, du catalogue intégré. N'affirmer que les valeurs issues des scénarios Mock (or, temps, champions) et les relations (avant/après).

## Proof and skip reporting

- Capturer l'action et l'état obtenu ; les captures portent l'URL et le build.
- Toute mutation de config se prouve par une seconde vue : `$V config`, puis `$V restart`.
- Signaler un chemin inaccessible avec la commande tentée et la précondition manquante.
- Un point d'entrée non piloté n'est pas vérifié par un autre.

## Feature entry contract

H1 + un paragraphe, puis exactement quatre H2 : `Sub-features`, `How to get to it (user POV)`, `Driving it with scio-verify` (commence par `Preconditions:`), `Gotchas`. Pas de détail d'implémentation.

## Features

- [Champ Select](./champ-select.md) : matchup, rôle, vis-à-vis, runes, set d'items, counters.
- [Partie en jeu](./in-game.md) : tableau décisionnel, item visé, panier au back, temps.
- [Overlay](./overlay.md) : affichage, modes, raccourcis globaux, sorts ennemis, disposition.
- [ARAM et Mayhem](./aram-mayhem.md) : modificateurs, augments, reroll, correction manuelle.
- [Débrief et historique](./debrief.md) : page `Historique`, fiche post-game, notes de matchup, stats perso.
- [Réglages](./settings.md) : pages `Overlay`, `Pool` et `Réglages` : widgets, élo, champion pool, clés IA, raccourcis, persistance.
