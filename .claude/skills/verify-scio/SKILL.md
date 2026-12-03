---
name: verify-scio
description: Lance et pilote la vraie app desktop Scio (binaire Tauri + WebKitGTK, fenêtres main et overlay) sous Xvfb pour prouver un comportement. À utiliser avant de déclarer terminé un changement visible de Scio (UI Solid, commandes Tauri, moteur décisionnel, overlay, raccourcis, config), pour reproduire un bug d'interface ou pour produire des captures de preuve.
---

# Vérifier Scio

Scio est une app desktop Tauri v2 : backend Rust (`src-tauri`, `crates/scio-core`), UI SolidJS dans deux fenêtres, `main` (compagnon) et `overlay`. Sous Linux, le client LoL est remplacé par le moteur Mock intégré ; l'utilisateur choisit un scénario dans la barre de debug.

Tout passe par un script sans dépendance npm. Commandes à lancer depuis la racine du dépôt :

```bash
V=.claude/skills/verify-scio/scripts/scio-verify.mjs
```

Lire ensuite [features/README.md](features/README.md), puis le fichier de la fonctionnalité touchée.

## Launch

```bash
$V launch
```

Prêt quand la commande affiche `prête : http://localhost:<port> display :<n> source mock` (code 0). Compter ~10 s à chaud, quelques minutes si `target/` est vide.

Elle installe `node_modules` si absent, compile `target/debug/scio` sur un port Vite propre au worktree (`TAURI_CONFIG`), démarre Xvfb, Vite et un bus D-Bus privé, puis `WebKitWebDriver` ouvre le binaire avec un `HOME` jetable vide. Aucune donnée ni migration à préparer.

- `SCIO_MOCK=1` est imposé : aucun client LoL réel n'est contacté. `$V launch --live` démarre sur la source LCU/Live Client ; sans League of Legends, seul l'état d'attente est vérifiable.
- Prérequis : `cargo`, `pnpm`, Node 24, `Xvfb`, `WebKitWebDriver`, `dbus-run-session`, `import` (ImageMagick), `python3` avec `libXtst`.
- Deux worktrees tournent en parallèle sans se voir. Une seule instance par worktree : `launch` refuse la seconde.
- Une modification de `src/` est rechargée à chaud par Vite et remet l'état UI à zéro. Une modification Rust exige `cleanup` puis `launch`.
- Si `launch` échoue en route, lancer `$V cleanup` avant de réessayer.

Pour redémarrer l'app en gardant sa config (preuve de persistance) : `$V restart`.

## Doctor

```bash
$V doctor
```

Lecture seule, code 1 au moindre `FAIL` : instance, binaire de ce worktree, Rust non modifié depuis le lancement, Vite, `HOME` jetable, les deux fenêtres, log sans `ERROR`. À lancer en premier dès que quelque chose paraît anormal.

## Drive

| Commande | Effet |
| --- | --- |
| `$V controls [--in <css>]` | liste les contrôles visibles, leur nom, valeur, état |
| `$V text [css]` | texte visible (`main`, `body`, …) |
| `$V click "<nom>" [--right]` | vrai clic souris WebDriver ; après `--right`, `drag` exige un `restart` |
| `$V fill "<nom>" "<valeur>"` | vide puis saisit ; pour un `select`, choisit l'option par son texte |
| `$V press <Enter\|Escape\|Tab\|touche\|Control+1>` | touche ou combinaison (`Control`, `Alt`, `Shift`) vers l'élément actif de la page |
| `$V hotkey "<F8\|Alt+Shift+E>"` | raccourci **global** injecté dans X (XTEST) |
| `$V drag "<nom>" <dx> <dy>` | glisser-déposer en pixels |
| `$V wait "<texte>" [--gone] [--timeout ms]` | attend un texte, échoue après 10 s |
| `$V capture <libellé> [--in <css>] [--root]` | PNG + `.txt` (URL, build, texte, contrôles) ; `--in main` remonte d'abord en haut de page, `--root` photographie tout l'écran X |
| `$V config` / `$V log` | `config.toml` écrit par l'app / log applicatif |

- `--window overlay` sur n'importe quelle commande vise la fenêtre overlay.
- `<nom>` = aria-label, label, texte, placeholder, alt d'icône ou title ; égalité d'abord, préfixe ensuite, casse ignorée. Nom ambigu : la commande échoue, ajouter `--nth 0` ou `--in <css>`. Contrôle sans nom : `css=<sélecteur>`.
- `wait` ignore la casse et cherche dans toute la page : choisir un texte propre à l'état visé, pas un libellé déjà affiché.
- Scénarios : `$V click "1. Champ Select"`, `"2. Faille"`, `"3. ARAM"`, `"4. Mayhem"`, `"Veille"`.

## Evidence

Tout va dans `target/verify-scio/<run>/` (ignoré par git, chemin affiché par `launch`) : captures numérotées, `journal.log` (chaque action avec son résultat) et, au cleanup, `app.log`, `config.toml`, `vite.log`, `webdriver.log`.

- Suivre le chemin utilisateur : clics, saisies et raccourcis réels. Jamais `invoke()`, un setter Solid, ni une écriture directe de `config.toml`.
- Capturer l'avant, l'action, l'état obtenu, pas seulement l'écran final. Ouvrir les PNG : `OK` signifie seulement que le geste a été envoyé.
- Vérifier l'effet de bord : `config` et `restart` pour un réglage, `log` pour un raccourci ou un scénario.
- Le Mock ne remplace que la frontière LoL. Les imports runes/items y sont **simulés** (aucun fichier, aucun LCU) : ils prouvent l'UI et la commande Tauri, pas l'écriture dans le client.
- Citer l'identifiant de sous-fonctionnalité et le point d'entrée avec chaque preuve.

Hors de portée sous Linux : ancrage Win32 et click-through, survol natif, masquage sur `Alt+Tab`, capture d'écran et OCR Windows, DPAPI, NSIS, autostart Windows, CSP (l'app charge `devUrl`). Les signaler non vérifiés.

## Cleanup

```bash
$V cleanup
```

Arrête uniquement les processus portant `SCIO_VERIFY_RUN=<ce run>` dans leur environnement, supprime `/tmp/scio-verify-<hash>`, conserve `target/verify-scio/<run>/`. `cargo clean` efface ces preuves : les copier avant. Idempotent, à lancer après chaque itération ratée.

## Helpers

- `scripts/scio-verify.mjs` : toutes les commandes ci-dessus.
- `scripts/x-hotkey.py` : appelé par `hotkey` ; seul : `DISPLAY=:<n> .claude/skills/verify-scio/scripts/x-hotkey.py Alt+Shift+E`. Toujours fixer `DISPLAY` sur celui affiché par `launch`.
