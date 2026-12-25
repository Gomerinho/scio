# Scio

## Commandes
- Nouveau worktree, avant la première compilation : `bash scripts/seed-target.sh`
- Cœur Rust : `pnpm lint:core && pnpm test:core`
- Suite complète : `pnpm check`
- Smoke GUI : `pnpm smoke:tauri`

## Machine partagée
Plusieurs agents compilent souvent en même temps.
- **`/tmp` est en RAM, avec un quota** : jamais de `target`, de worktree ni de vidéo dedans. Utiliser `target/` ou `~/.cache`. Plein, il fait échouer les compilations (« Disk quota exceeded »).
- **Un seul `cargo` lourd à la fois**, dans le `target/` du worktree. Un `CARGO_TARGET_DIR` à part pour clippy recompile les dépendances.
- **Pendant le travail** : `pnpm test:core <filtre>`. **Avant de pousser** : `pnpm check` une seule fois, sans `lint:core` ni `test:core` juste avant, car `-p scio-core` et `--workspace` ne partagent pas toutes leurs compilations.
- **Attendre une commande** : `wait` sur son PID, jamais une boucle `pgrep cargo`, qui voit aussi les compilations des autres agents.
- **Mesurer une performance** : regarder `uptime` avant. Si la machine est chargée, comparer le temps CPU et non le temps réel.
- **En partant** : supprimer ses propres fichiers volumineux du scratchpad.

## Principes
- **Minimalisme** : changement minimal qui résout le besoin, zéro abstraction spéculative.
- **Tests ciblés** : tester uniquement la logique non triviale (transitions, scoring, solveurs, parsers).
- **UI (`fr_FR`)** : identité sombre « Encre & Signal », un seul bouton signal par écran, couleur doublée d'une forme/mot, `tabular-nums` sur chiffres dynamiques, overlay compact (détails au survol).
- **Domaine** : logique métier dans `crates/scio-core`, conformité Riot/Vanguard (import runes sur clic explicite, zéro automatisation).
