# Champ Select

Pendant la sélection, l'utilisateur voit son matchup, corrige rôle et vis-à-vis, compare builds et counters, et importe runes, set d'items et sorts depuis la barre « À importer ».

## Sub-features

- `cs-empty` affiche l'attente hors sélection.
- `cs-matchup` affiche champion, rôle et vis-à-vis détectés.
- `cs-opponent` remplace le vis-à-vis et permet d'y revenir.
- `cs-role` change le rôle et recalcule le build.
- `cs-runes` choisit une page de runes (pills de la carte Runes).
- `cs-build` choisit une page de build (pills de la carte Build).
- `cs-import` importe depuis la barre « À importer » : « Tout importer » ou le menu du chevron.
- `cs-counters` liste les counters du vis-à-vis.
- `cs-coach` classe le champion pool selon la draft et suggère des bans.
- `cs-spells` place Saut éclair sur D ou F (bouton échange de la ligne Départ).
- `cs-bench` classe le banc ARAM.

## How to get to it (user POV)

- Entrer en Champ Select (scénario `1. Champ Select`) : un toast `Sélection des champions en cours` propose `Ouvrir`.
- Page `Partie` : elle suit la phase. Les onglets `Build & runes`, `Counters` et `Draft coach` sont dans la barre du haut (masqués en ARAM).

## Driving it with scio-verify

Preconditions: baseline, scénario `Veille`.

- **Attente.** Ouvrir la page hors sélection.
  ```bash
  $V click "Partie"
  $V wait "Pas de sélection des champions en cours"
  ```
- **Matchup.** Entrer en sélection : Ahri mid contre Syndra.
  ```bash
  $V click "1. Champ Select"
  $V wait "Draft Ranked détectée — vis-à-vis Syndra"
  $V wait "Vis-à-vis détecté Syndra"
  $V capture cs-matchup --in main
  ```
- **Vis-à-vis.** Cliquer un ennemi : la carte et la note suivent.
  ```bash
  $V click "Choisir Aatrox comme vis-à-vis"
  $V wait "Note sur Aatrox"
  ```
- **Rôle.** Passer top : le build reste affiché.
  ```bash
  $V fill "Rôle" "Top"
  $V capture cs-role-top
  ```
- **Note.** Ouvrir l'éditeur sous les runes, puis le fermer.
  ```bash
  $V click "Note sur Aatrox"
  $V click "Fermer"
  ```
- **Imports.** Tout importer : trois toasts de succès et trois ✓ dans la barre ; le chevron ouvre le menu.
  ```bash
  $V click "Tout importer"
  $V wait "Sorts importés (simulé)"
  $V click "Choisir quoi importer"
  $V capture cs-menu
  $V press Escape
  ```
- **Counters.** Ouvrir l'onglet de la barre du haut.
  ```bash
  $V click "Counters"
  $V wait "Counters contre Syndra"
  $V wait "Ton pool est mis en avant."
  $V capture cs-counters
  ```

- **Draft Coach.** Ouvrir l'onglet de la barre du haut (pool vide par défaut : le remplir dans la page `Pool`).
  ```bash
  $V click "Draft coach"
  $V wait "Besoins de ton équipe"
  ```
- **Sorts.** Échanger Saut éclair entre D et F.
  ```bash
  $V click "Build & runes"
  $V click "Saut éclair sur F"
  ```
- **Banc.** Scénario ARAM. Le héros montre le banc compact ; le détail (infligés, subis, « Apporte : … », victoire) est dans la carte « Banc ARAM » sous le build, que `--in "main ul"` amène à l'écran.
  ```bash
  $V click "1b. Champ Select ARAM"
  $V wait "Banc ARAM"
  $V capture cs-bench --in "main ul"
  ```

## Gotchas

- En Mock, aucune statistique OP.GG : le coach et le banc ne se basent que sur la composition, et aucun ban n'est suggéré.
- Les imports sont simulés en Mock : rien n'est écrit dans un client LoL.
- Les boutons d'import ne sont plus dans les cartes : la barre « À importer » est hors du conteneur `main`.
- Le menu du chevron couvre l'écran d'un fond invisible : le fermer (Échap) avant de cliquer ailleurs.
- `capture --in main` fait défiler la page de quelques pixels : préférer `capture` seul pour juger le défilement.
