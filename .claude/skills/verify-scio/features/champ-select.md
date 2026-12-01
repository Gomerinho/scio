# Champ Select

Pendant la sélection, l'utilisateur voit son matchup, corrige rôle et vis-à-vis, compare builds et counters, et importe runes et set d'items en un clic.

## Sub-features

- `cs-empty` affiche l'attente hors sélection.
- `cs-matchup` affiche champion, rôle et vis-à-vis détectés.
- `cs-opponent` remplace le vis-à-vis et permet d'y revenir.
- `cs-role` change le rôle et recalcule le build.
- `cs-runes` choisit une page et l'importe.
- `cs-build` choisit une page de build et importe le set d'items.
- `cs-counters` liste les counters du vis-à-vis.
- `cs-coach` classe le champion pool selon la draft et suggère des bans.
- `cs-spells` place Saut éclair sur D ou F et importe les sorts.
- `cs-bench` classe le banc ARAM.

## How to get to it (user POV)

- Entrer en Champ Select : l'onglet s'ouvre seul (scénario `1. Champ Select`).
- Choisir l'onglet `Champ Select`.

## Driving it with scio-verify

Preconditions: baseline, scénario `Veille`.

- **Attente.** Ouvrir l'onglet hors sélection.
  ```bash
  $V click "Champ Select"
  $V wait "Pas de sélection des champions en cours"
  ```
- **Matchup.** Entrer en sélection : Ahri mid contre Syndra.
  ```bash
  $V click "1. Champ Select"
  $V wait "Draft Ranked détectée — vis-à-vis Syndra"
  $V wait "Vis-à-vis détecté Syndra"
  $V capture cs-matchup --in main
  ```
- **Vis-à-vis.** Cliquer un ennemi, puis revenir.
  ```bash
  $V click "Aatrox"
  $V wait "Revenir à Syndra"
  $V click "Revenir à Syndra"
  $V wait "Vis-à-vis détecté Syndra"
  ```
- **Rôle.** Passer top puis revenir mid ; le build reste affiché.
  ```bash
  $V click "Top" --in "[aria-label='Sélection du rôle']"
  $V capture cs-role-top
  $V click "Mid" --in "[aria-label='Sélection du rôle']"
  ```
- **Runes.** Choisir la page alternative et l'importer : le bouton devient `✓ Runes importées`.
  ```bash
  $V click "Alt #2"
  $V click "Importer dans le client"
  $V wait "Runes importées (simulé)"
  $V wait "✓ Runes importées"
  ```
- **Set d'items.** Choisir la page de build et importer.
  ```bash
  $V click "Alternative #2"
  $V click "Importer le set d'items (1 clic)"
  $V wait "Set d'items importé (simulé) : Scio • Ahri"
  $V wait "importée"
  $V capture cs-imported
  ```
- **Counters.** Ouvrir l'onglet.
  ```bash
  $V click "Counters"
  $V wait "Counters contre Syndra"
  $V capture cs-counters
  ```

- **Draft Coach.** Ouvrir l'onglet (pool vide par défaut : le remplir dans Paramètres).
  ```bash
  $V click "Draft Coach"
  $V wait "Besoins de ton équipe"
  ```
- **Sorts.** Passer Saut éclair sur F puis importer.
  ```bash
  $V click "Build & runes"
  $V click "F"
  $V click "Importer les sorts"
  $V wait "✓ Sorts importés"
  ```
- **Banc.** Scénario ARAM.
  ```bash
  $V click "1b. Champ Select ARAM"
  $V wait "Banc ARAM"
  ```

## Gotchas

- En Mock, aucune statistique OP.GG : le coach et le banc ne se basent que sur la composition, et aucun ban n'est suggéré.
- Les imports sont simulés en Mock : rien n'est écrit dans un client LoL.
- `Recommandée` (runes) et `Recommandé` (build) sont deux contrôles distincts, et le préfixe `Recommandé` est ambigu.
- L'état `✓` est lié à la page active : en choisir une autre le retire.
