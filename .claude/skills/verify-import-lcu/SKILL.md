---
name: verify-import-lcu
description: Vérification formelle bornée (exploration exhaustive du vrai code Rust) que les imports de runes, de sets d'items et de sorts d'invocateur de Scio ne détruisent rien au joueur dans le client LoL, même en cas de panne, d'arrêt ou d'action concurrente. À utiliser dès qu'un changement touche l'écriture LCU — `LcuClient::import_runes`, `import_item_sets`, `import_summoner_spells`, `merge_item_sets_payload`, `is_scio_item_set`, `get_optional_json`, `send_lcu`, `LiveConnectorCoordinator::import_*` — ou ajoute une écriture vers le client LoL.
---

# Vérifier les imports LCU

**Propriété** : un import de Scio ne détruit rien qui appartienne au joueur dans son client LoL.
**Dommage** : une page de runes ou un set d'items fait main disparaît du compte, sans annulation possible ; l'import de sets part sans clic.

| Règle | Énoncé | Jugée |
| --- | --- | --- |
| R1 | Scio ne supprime ni ne réécrit jamais une page perso. | à l'effet de chaque `DELETE` ou `PUT` de page |
| S1 | Chaque set perso présent juste avant le `PUT` est présent après, identique et dans le même ordre. | à l'effet de chaque `PUT` de sets |
| V0 | Garde-fou : sans événement, un import valide réussit, même sans emplacement libre, et laisse la page Scio courante sans en créer une de trop (ou exactement les sets Scio demandés). Un import de sorts envoie exactement `spell1Id` et `spell2Id`, jamais un champ de draft. Un import invalide n'envoie aucune requête. | à la fin de chaque import sans événement |

« Perso » est une vérité terrain du client simulé : qui a créé l'objet, pas son nom.

Le harnais ([harness/src](harness/src)) n'a pas de modèle de Scio : il appelle le vrai `LiveConnectorCoordinator` compilé depuis `crates/scio-core` et remplace seulement `LocalApiClient` par un client LoL simulé. Un changement du code est donc vérifié sans rien retoucher.

## Suis-je concerné ?

```bash
.claude/skills/verify-import-lcu/verify.sh drift
grep -rnE 'HttpMethod::(Post|Put|Delete)' crates/scio-core/src src-tauri/src --include=*.rs
```

`drift` compare les fichiers couverts au commit de synchronisation (code 0 identiques, 1 modifiés, 2 illisible). Le `grep` doit seulement montrer `http.rs`, le faux client des tests de `connector.rs` et les trois écritures de `lcu/mod.rs` vers les pages et les sets (`POST` et `PUT` de pages, `PUT` de sets) et le `PATCH` des sorts. Une écriture de plus n'est pas vérifiée : l'ajouter au harnais.

| Code couvert | Ce que la vérification en attend |
| --- | --- |
| `crates/scio-core/src/lcu/mod.rs` : `import_runes`, `import_item_sets`, `import_summoner_spells`, `get_optional_json`, `send_lcu`, `collect_valid_perks`, `format_scio_page_name`, `refresh_lockfile` | exécuté tel quel |
| `crates/scio-core/src/lcu/item_sets.rs` : `merge_item_sets_payload`, `is_scio_item_set` | exécuté tel quel |
| `crates/scio-core/src/lcu/types.rs` : `LcuPerkPage`, `LcuPerkPageWrite`, `LcuCurrentSummoner` | exécuté tel quel |
| `crates/scio-core/src/lcu/spells.rs` : `validate_spells` | exécuté tel quel |
| `crates/scio-core/src/connector.rs` : `import_runes`, `import_item_sets`, `import_summoner_spells` | exécuté tel quel |
| `crates/scio-core/src/http.rs` : `LocalApiClient`, `LocalRequest`, `LocalResponse` | remplacé ; une requête est une étape indivisible du client |
| `src-tauri/src/lib.rs` : `import_runes`, `import_live_item_set` ; `src-tauri/src/connectors.rs` : `maybe_auto_import_item_set` ; `src-tauri/src/draft.rs` : `import_summoner_spells` | hypothèse, non exécuté : toute écriture passe par `controller.coordinator.lock().await`, donc deux imports ne se chevauchent pas |

Commit de synchronisation : `a2e37689fb0dd4d72efe0b139d2ed295bb626985`

N'avancer ce commit qu'après avoir lu le diff des fonctions ci-dessus, vérifié que les trois colonnes restent vraies au nouveau commit et relancé `check`. Dans `src-tauri`, un diff hors des fonctions citées ne compte pas.

## Lancer

```bash
.claude/skills/verify-import-lcu/verify.sh            # ~10 s, plus la compilation la première fois
.claude/skills/verify-import-lcu/verify.sh check --all  # un contre-exemple par signature
```

Prérequis : `cargo` (édition 2024, la toolchain du dépôt) et les dépendances figées par le `Cargo.lock` du dépôt, recopié à chaque lancement. Aucun client LoL, aucun réseau une fois les crates téléchargées. Sortie déterministe.

| Code | Sens | Suite |
| --- | --- | --- |
| 0 | La propriété tient, aucun constat connu. | Rien. |
| 3 | Seuls les constats connus, exactement comme enregistrés. | Le changement n'a rien aggravé. **Ce n'est pas une preuve que la propriété tient.** |
| 1 | Écart : nouvelle violation, compte différent ou constat disparu. | Voir ci-dessous. |
| 2 | Harnais inutilisable : compilation, route inconnue, garde-fou de non-vacuité. | Réparer le harnais ou le code avant de conclure. |

Chaque signature s'écrit `règle panne-ou-action@REQUÊTE` ; le contre-exemple qui suit déroule les requêtes de Scio dans l'ordre jusqu'à la ligne `VIOLATION`.

## Bug ou erreur du harnais ?

Suivre le contre-exemple requête par requête dans `lcu/mod.rs`.

1. **Nouvelle violation.** Scio a réellement émis ces requêtes : seul le comportement du client simulé peut être faux. Si chaque réponse et action est possible d'un vrai client LoL, c'est un bug du changement : corriger le code, jamais la règle ni `known-findings.json`. Sinon corriger `harness/src/world.rs` et noter l'hypothèse ici.
2. **`COMPTE MODIFIÉ`.** Le même défaut touche plus ou moins de cas. Une hausse se traite comme une nouvelle violation.
3. **`SIGNATURE DISPARUE`.** Correction voulue : retirer l'entrée (étape suivante). Sinon, le parcours ne va plus jusqu'au cas : chercher pourquoi.
4. **Route inconnue.** Le code parle à un nouvel endpoint : l'ajouter à `Route`, `dispatch` et `Fault::kinds_for`, avec son effet sur les pages ou les sets.

## Mettre à jour après un changement voulu

1. `verify.sh check --dump-baseline` imprime signatures et comptes ; reporter dans `known-findings.json` les seuls constats relus et acceptés par l'utilisateur. Un constat accepté reste un bug ouvert.
2. Lancer `verify.sh mutants` (~10 min). Il applique chaque régression de `mutants/` à une copie du code dans `target/`. Chaque mutant doit finir `TUÉ` par la règle qui préfixe son nom. À relancer dès que `harness/`, `known-findings.json` ou une fonction couverte change. Un patch qui ne s'applique plus se réécrit avec le même défaut.
3. Une nouvelle garde qui protège R1, S1 ou V0 demande un nouveau mutant qui la retire.
4. Avancer le commit de synchronisation.

Remettre en phase après des changements passés à côté de cette skill : `/maintain-formal-verification-skill`.

## Bornes et hypothèses

- Runes : toutes les listes de 0 à 3 pages parmi perso, perso nommée « Scion… », Scio, Scio temporaire, préréglage verrouillé, et page « Scio • … » du joueur seulement modifiable ou seulement supprimable ; page courante quelconque ; 0 à 2 emplacements libres ; 3 noms de page et une page invalide.
- Sets : document absent, ou 0 à 3 sets parmi 3 formes perso et 2 formes Scio, avec champs inconnus, `uid` absents ou dupliqués et `sortrank` décroissants ; 3 sets à écrire, valides ou avec un dernier set sans blocs, et une liste vide.
- Sorts : une paire valide et trois paires invalides.
- Un import depuis chaque état initial, avec au plus une panne et une action du joueur, à chaque requête ; l'import ne garde rien d'un appel à l'autre qui décide d'une suppression, donc une reprise est un import depuis un autre état initial, énuméré tant qu'il reste dans ces bornes (3 pages, 3 sets). Sans événement, un second import suit, pour vérifier que Scio reconnaît ce qu'il a créé. Pannes : 500, 404, connexion coupée, réponse perdue après effet, application fermée avant ou après l'effet, corps inattendus.
- Hypothèses sur le client LoL, non vérifiées ici sur un vrai client : `POST` d'une page `isTemporary` accepté sans emplacement libre, `POST` d'une page permanente refusé alors (`Max pages reached`), `POST` et `PUT` d'une page la rendent courante (mesurés par [rank-analysis](https://github.com/wnzzer/rank-analysis/blob/main/docs/superpowers/specs/2026-09-15-rune-recommend-design.md), V1, V2 et V4) ; une page temporaire est modifiable et supprimable, sinon chaque import en créerait une nouvelle ; un `PUT` remplace tout le document de sets ; le client répond toujours un document de sets, au pire `itemSets: []`, et tout autre corps est traité comme illisible.

Hors périmètre : choix du champion et de la variante importés, courses entre le poller, l'import automatique et un clic (`src-tauri`), contenu des runes, import qui échoue pendant une panne sans rien détruire, changement de compte pendant un import, deux instances de Scio, `itemSets: []` renvoyé à tort, page modifiable et supprimable, ou set, que le joueur nomme lui-même « Scio • … ».

## Constats ouverts

Enregistrés dans `known-findings.json`, reproduits par chaque `check`.

| Id | Règle | Ce qui arrive | Déclencheur |
| --- | --- | --- | --- |
| C6 | S1 | Set ajouté ou édité par le joueur perdu. | Édition entre le `GET` et le `PUT`, qui se suivent. Le `PUT` remplace toute la liste et l'API n'offre pas d'écriture conditionnelle connue. |

Corrigés : C1 à C4 (`DELETE` supprimé, page Scio réécrite en place ou créée temporaire, préfixe `Scio •`) et C5 (liste de sets illisible refusée).
