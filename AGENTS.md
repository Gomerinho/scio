# Scio — Règles de développement strictes

## Principes ($ponytail + $no-comments)
- **Minimalisme** : résoudre le besoin avec le moins de code et de dépendances possible. Aucune abstraction spéculative, aucun wrapper inutile, aucun code « pour plus tard ».
- **Zéro commentaire (`$no-comments`)** : le code doit être auto-explicatif par ses noms et ses types. Tout commentaire dans `src/`, `crates/` et `src-tauri/src/` est interdit par `pnpm lint:policy`, à la seule exception des raccourcis documentés `// shortcut: <limite>, <quand améliorer>`.
- **Tests pertinents et minimaux** : n'écrire des tests unitaires que sur la logique non triviale (transitions d'état, persistance, scoring, solveurs, parsers). Zéro test de getters, de constantes ou de boilerplate.
- **Séparation `scio-core` / `src-tauri`** : toute la logique métier pure (BDD items, providers méta, moteur décisionnel, optimiseur composants, IA, mock, état, config) vit dans `crates/scio-core` (zéro dépendance Tauri/GTK) afin que `pnpm lint:core` et `pnpm test:core` tournent en < 1 s.
- **Design** : toute interface (fenêtre principale, overlay, nouvel écran ou composant) suit `docs/DESIGN.md`, qui se met à jour dans le même commit qu'un jeton ou un composant.
- **Performance overlay** : une seule fenêtre transparente en jeu, zéro `backdrop-filter` / `backdrop-blur` (interdit par `pnpm lint:policy`), zéro LLM local.

## Qualité & Gates obligatoires
Pendant l'itération rapide sur le cœur Rust : `pnpm lint:core && pnpm test:core`.
Avant de considérer une tâche terminée, lancer `pnpm check` :
1. `pnpm lint:policy` — interdit les commentaires (hors `// shortcut:`), `backdrop-filter`/`backdrop-blur` et les désactivations de lint (`eslint-disable`, `oxlint-disable`, `@ts-ignore`, `@ts-expect-error`, `@ts-nocheck`, `#[allow(...)]`).
2. `pnpm typecheck` — `tsc --noEmit` (TypeScript 7 natif Go) en mode strict maximal (`noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `erasableSyntaxOnly`, etc.).
3. `pnpm lint:ts` — Oxlint (Rust) + `oxlint-tsgolint` (`--type-aware`, catégories `correctness`/`suspicious`/`perf`/`pedantic`) + `eslint-plugin-solid` + limites de complexité et taille de fonction.
4. `pnpm lint:rust` — `cargo fmt --all --check` + `cargo clippy -q --workspace --all-targets -- -D warnings` (all + pedantic + nursery + restriction : zéro `unwrap`, `expect`, `panic`, `todo`, `dbg`, `println`, complexité cognitive ≤ 15, fonctions ≤ 60 lignes).
5. `pnpm test:rust` — tests unitaires Rust essentiels (`--workspace`).
6. `pnpm smoke:tauri` — démarrage réel du binaire GTK/WebKitGTK sous `Xvfb` (vérifie le lancement sans crash, le log rotatif `"Scio démarré"` et le rendu pixel effectif de la fenêtre WebView ; `SCIO_SMOKE_SHOT=/chemin.png pnpm smoke:tauri` sauve la capture).
