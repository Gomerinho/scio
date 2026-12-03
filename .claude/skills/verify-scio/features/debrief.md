# Débrief et historique

Après une partie, l'utilisateur lit une fiche courte, note le matchup et retrouve ses winrates personnels ; tout survit au redémarrage.

## Sub-features

- `db-note` enregistre une note de matchup et la réaffiche dans l'overlay pendant 2 minutes.
- `db-record` enregistre la partie au retour client, jamais pendant.
- `db-report` affiche courbe, constats et achats.
- `db-ai` produit une leçon en un seul appel.
- `db-history` propose le champion pool depuis l'historique.

## How to get to it (user POV)

- Page `Historique` (liste des parties, stats perso sous la liste, débrief de la partie choisie à droite ; état vide sans partie enregistrée) ; au retour client, un toast `Débrief prêt` propose `Ouvrir`. La page `Partie` garde aussi le dernier débrief.
- Page `Partie` en Champ Select, carte `Ta note de matchup`.
- Page `Pool`, bouton `Synchroniser depuis l'historique`.

## Driving it with scio-verify

Preconditions: source live contre `scripts/fake-lol.py`, un client LoL simulé dont le temps de jeu avance de 15 s par seconde. Il remplace la baseline Mock.

- **Lancer.**
  ```bash
  mkdir -p target/tmp
  export SCIO_LCU_LOCKFILE=$PWD/target/tmp/lockfile SCIO_LIVE_CLIENT_URL=http://127.0.0.1:29991
  python3 .claude/skills/verify-scio/scripts/fake-lol.py 29991 "$SCIO_LCU_LOCKFILE" &
  $V launch --live
  ```
- **Note.**
  ```bash
  curl -s localhost:29991/ctl/phase/ChampSelect
  $V fill "Note Ahri vs Syndra" "Attention à son E."
  $V press Tab
  $V wait "Enregistrée"
  curl -s localhost:29991/ctl/start/1
  $V --window overlay wait "Attention à son E."
  ```
- **Partie puis débrief** (attendre `gt` > 1720). `memory.db` garde sa date de modification jusqu'à `EndOfGame`.
  ```bash
  curl -s localhost:29991/ctl/ended/true
  curl -s localhost:29991/ctl/phase/EndOfGame
  $V click "Historique"
  $V wait "Victoire"
  $V capture db-report
  $V restart
  ```
- **Historique.** Cliquer une autre ligne de la liste change le débrief affiché.
  ```bash
  $V click "Pool"
  $V click "Synchroniser depuis l'historique"
  $V wait "Tout ajouter"
  ```

## Gotchas

- Sans `EndOfGame`, la fiche n'apparaît qu'après 60 s, avec le résultat de l'événement `GameEnd`. Sans aucun résultat connu, rien n'est enregistré.
- `/ctl/<clé>/<valeur>` renvoie l'état du faux client, dont `gt` et le nombre d'appels IA (`ai`). Pour `db-ai`, régler l'URL IA sur `http://127.0.0.1:29991/v1` et une clé quelconque.
