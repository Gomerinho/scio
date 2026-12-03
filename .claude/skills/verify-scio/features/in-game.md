# Partie en jeu

Pendant une partie, la page `Partie` montre l'écart d'or, la menace, l'item conseillé et le panier à acheter selon l'or en poche.

## Sub-features

- `ig-empty` affiche l'absence de partie.
- `ig-header` affiche champion, temps, or et objectifs.
- `ig-target` vise un autre item.
- `ig-time` fait avancer temps, or et objectifs.
- `ig-back` recalcule le panier à la fontaine.
- `ig-tempo` montre les signaux de tempo du mock : timer d'inhibiteur, badge de point de compétence, alerte Zhonya ennemie.

## How to get to it (user POV)

- Lancer une partie (scénario `2. Faille`) : un toast `Partie en cours` propose `Ouvrir`.
- Page `Partie`.

## Driving it with scio-verify

Preconditions: baseline, scénario `Veille`.

- **Tient dans 1120×740.** Avec la `DebugBar`, l'en-tête et le tableau ne bougent pas ; la colonne de droite défile seule (`$V click` d'une option de `Prochain item` ne déplace pas l'en-tête).
- **Sans partie.** Ouvrir la page.
  ```bash
  $V click "Partie"
  $V wait "Aucune partie en cours"
  ```
- **En partie.** Ahri à 14:20 avec 1 420 d'or.
  ```bash
  $V click "2. Faille"
  $V wait "1 420g en poche"
  $V wait "Face à Syndra"
  $V wait "À acheter maintenant"
  $V capture ig-before --in main
  ```
- **Item visé.** Cliquer le 3e conseil : la carte et l'ordre des composants changent.
  ```bash
  $V click "3" --in main
  $V capture ig-target
  ```
- **Temps.** Avancer de 2 min : 16:20, +720 d'or, Dragon et Héraut en vie.
  ```bash
  $V click "+2m"
  $V wait "Temps avancé de +120s (16:20)"
  $V wait "2 140g en poche"
  $V wait "Dragon infernal En vie"
  ```
- **Back.** Saisir 2 150 et revenir à la base : le panier part de 2 150.
  ```bash
  $V fill "css=footer input[type=number]" 2150
  $V click "Back"
  $V wait "À la fontaine"
  $V wait "Achète maintenant"
  $V wait "2 150g → reste"
  $V capture ig-back
  ```
- **Tempo.** Dans l'overlay (scénario `2. Faille`), le timer `Inhib bot` à `3:00` apparaît avec les objectifs et le badge `+` suit le point de compétence libre d'Ahri. Après `+2m`, l'alerte `Sablier de Zhonya` / `Stase` de Kai'Sa s'affiche une seule étape, puis disparaît au `+` suivant.
  ```bash
  $V click "2. Faille"
  $V wait "Inhib bot" --window overlay
  $V click "+2m"
  $V wait "Stase" --window overlay
  $V capture ig-tempo --window overlay
  ```

## Gotchas

- Cliquer la barre de debug fait défiler la page vers le bas : capturer avec `--in main` pour voir l'en-tête.
- Les icônes se chargent depuis Internet : une capture prise trop tôt montre des cases grises.
- `+2m` au-delà de 16:20 donne le Sablier de Zhonya à Kai'Sa : l'écart d'or se creuse, c'est voulu.
