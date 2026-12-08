# Scio

## Commandes
- Cœur Rust : `pnpm lint:core && pnpm test:core`
- Suite complète : `pnpm check`
- Smoke GUI : `pnpm smoke:tauri`

## Vérification UI
- Tout changement d'interface passe `pnpm ui:shot [scénario]` avant la PR : captures de l'app réelle dans WebKitGTK (le moteur de Tauri) avec des fiches rejouées, échec si un élément listé dans `stable` bouge entre deux captures, si un bloc déborde ou si deux textes se chevauchent (barre MOCK DEV masquée). Résultats dans `target/ui-shots/`. État non couvert → ajoute un scénario à `scripts/ui-scenarios.json`.
- Fiche absente ou sortie du moteur modifiée (libellés, builds) → `pnpm fixtures:record Champion/rôle[/Adversaire]` (`mayhem` = ARAM du Chaos). Pilote l'app Tauri via `tauri-driver` (`cargo install tauri-driver --locked`), réseau requis.
- `pnpm dev` + `pnpm dev:mock` : l'app complète dans un navigateur, fiches servies depuis `fixtures/`.
- Les outils `preview_*` de T3 sont autorisés pour vérifier ton propre travail UI, sans demander : itération rapide en Chromium, `ui:shot` reste la référence WebKitGTK.

## Principes
- **Minimalisme** : changement minimal qui résout le besoin, zéro abstraction spéculative.
- **Tests ciblés** : tester uniquement la logique non triviale (transitions, scoring, solveurs, parsers).
- **UI (`fr_FR`)** : identité sombre « Encre & Signal », un seul bouton signal par écran, couleur doublée d'une forme/mot, `tabular-nums` sur chiffres dynamiques, overlay compact (détails au survol).
- **Domaine** : logique métier dans `crates/scio-core`, conformité Riot/Vanguard (import runes sur clic explicite, zéro automatisation).
