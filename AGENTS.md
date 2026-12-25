# Scio

## Commandes
- Nouveau worktree, avant la première compilation : `bash scripts/seed-target.sh`
- Cœur Rust : `pnpm lint:core && pnpm test:core`
- Suite complète : `pnpm check`
- Smoke GUI : `pnpm smoke:tauri`

## Principes
- **Minimalisme** : changement minimal qui résout le besoin, zéro abstraction spéculative.
- **Tests ciblés** : tester uniquement la logique non triviale (transitions, scoring, solveurs, parsers).
- **UI (`fr_FR`)** : identité sombre « Encre & Signal », un seul bouton signal par écran, couleur doublée d'une forme/mot, `tabular-nums` sur chiffres dynamiques, overlay compact (détails au survol).
- **Domaine** : logique métier dans `crates/scio-core`, conformité Riot/Vanguard (import runes sur clic explicite, zéro automatisation).
