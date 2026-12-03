# Overlay

L'overlay affiche des widgets par-dessus le jeu. Il s'affiche, se déplie et se dispose depuis l'en-tête ou par raccourcis globaux.

## Sub-features

- `ov-toggle` affiche ou masque l'overlay.
- `ov-interactive` déplie les widgets et verrouille avec Échap.
- `ov-summoners` lance et annule un sort ennemi.
- `ov-layout` déplace un widget et mémorise sa position.
- `ov-widgets` masque un widget depuis le mode édition.

## How to get to it (user POV)

- Boutons `Overlay`, `Interactif`, `Disposer` de l'en-tête. En mode Disposer le canevas de la fenêtre principale est 16:9 et mis à l'échelle ; la fenêtre overlay garde ses coordonnées.
- Raccourcis globaux `F8`, `Alt+Shift+C`, `Alt+Shift+E`.
- Menu de la zone de notification (non pilotable sous Xvfb).

## Driving it with scio-verify

Preconditions: baseline, puis `2. Faille` chargé.

- **Afficher au clavier.** `F8` : la fenêtre overlay couvre l'écran X.
  ```bash
  $V click "2. Faille"
  $V wait "À acheter maintenant"
  $V hotkey F8
  $V wait "Back" --window overlay
  $V capture ov-shown --root
  $V capture ov-content --window overlay
  ```
- **Masquer au bouton.**
  ```bash
  $V click "Overlay"
  $V capture ov-hidden --root
  ```
- **Interactif au clavier, sortie par Échap.**
  ```bash
  $V hotkey Alt+Shift+C
  $V wait "Verrouiller" --window overlay
  $V capture ov-interactive --window overlay
  $V press Escape --window overlay
  $V wait "Verrouiller" --gone --window overlay
  ```
- **Interactif au bouton, sorts ennemis.** Lancer le 1er `Saut éclair` (Aatrox, 5:00) ; l'overlay se reverrouille seul.
  ```bash
  $V click "Interactif"
  $V wait "Verrouiller" --window overlay
  $V click "Saut éclair" --nth 0 --window overlay
  $V wait "4:5" --window overlay
  $V wait "Verrouiller" --gone --window overlay
  $V capture ov-summoner --window overlay
  ```
- **Disposer.** Entrer en édition au bouton, déplacer `Gold & Menace`, finir.
  ```bash
  $V click "Disposer"
  $V wait "Terminer (Échap)"
  $V drag "✥ Gold & Menace" 120 60
  $V capture ov-layout
  $V click "Objectifs" --nth 0
  $V click "Terminer (Échap)"
  $V wait "Terminer (Échap)" --gone
  $V config
  ```
  `config.toml` contient `[overlay.widgets.goldDiff]` avec `x` et `y` différents de 0.8 et 12, et `enabledWidgets` sans `objectives`.
- **Disposer au clavier.**
  ```bash
  $V hotkey Alt+Shift+E
  $V wait "Terminer (Échap)"
  $V press Escape
  $V wait "Terminer (Échap)" --gone
  ```
- **Annuler un sort.** Clic gauche sur le sort en cours (bascule lancer / annuler) : le compte à rebours disparaît. Le clic droit annule aussi, mais seulement en mode interactif : en verrouillé, l'overlay est toujours click-through et le Rust ne relaie que le clic gauche (événement `scio://overlay-click`, non vérifiable sous Linux).
  ```bash
  $V click "css=section.scio-surface button:has(.scio-cooldown)" --window overlay
  $V wait "4:" --gone --window overlay
  ```
- **Persistance.** Redémarrer : la position relue est celle enregistrée.
  ```bash
  $V restart
  $V click "Partie"
  $V click "Disposer"
  $V wait "Terminer (Échap)"
  $V capture ov-layout-restored
  ```

## Gotchas

- Après un `click --right`, WebKitWebDriver garde le bouton droit enfoncé : `drag` refuse jusqu'au prochain `restart`. Faire le clic droit en dernier.
- Sans compositeur, l'overlay transparent est noir opaque sous Xvfb. `--root` prouve qu'il est affiché ou masqué ; pour son contenu, `capture --window overlay` sans `--root`.
- Après un reverrouillage, `--root` peut ne montrer que la zone repeinte.
- L'overlay masqué garde un DOM : `text --window overlay` ne prouve pas qu'il est visible.
- Un clic sur un sort reverrouille l'overlay : c'est le comportement attendu.
- Un sort lancé est nommé par son compte à rebours, plus par `Saut éclair`.
- `Disposer` n'affiche le canevas d'édition que sur `Partie` (en jeu) et sur la page `Overlay` ; ailleurs, seule la fenêtre overlay passe en édition.
- `MODE ÉDITION` peut matcher ailleurs : attendre `Terminer (Échap)`.
