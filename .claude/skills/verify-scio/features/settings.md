# Réglages

L'utilisateur règle, sur les pages `Overlay`, `Pool` et `Réglages`, widgets, données, IA, raccourcis et champion pool ; chaque changement est enregistré immédiatement et survit au redémarrage.

## Sub-features

- `st-widgets` active ou masque un widget.
- `st-elo` change la tranche élo.
- `st-pool` ajoute et retire un champion par rôle.
- `st-hotkey` réaffecte un raccourci global.
- `st-ai-key` enregistre et efface une clé API.
- `st-persist` relit tout après redémarrage.
- `st-nav` change de page au clavier : `Ctrl+1` à `Ctrl+6`, dans l'ordre du rail, ignorés dans un champ de saisie.

## How to get to it (user POV)

- Page `Overlay` : widgets et mise en page seulement. Élo, source LoL et patch sont dans `Réglages`, section Données ; la source `mock` n'y apparaît qu'en développement.
- Page `Pool` : champion pool.
- Page `Réglages` (bas du rail) : sections Général, IA, Raccourcis, Données, Mises à jour sur deux colonnes. Un raccourci déjà pris par un autre affiche une erreur et n'est pas enregistré.
- Chaque enregistrement affiche le toast `Réglage enregistré` ; une erreur de store reste en toast jusqu'à `Fermer`.

## Driving it with scio-verify

Preconditions: baseline.

- **Ouvrir.**
  ```bash
  $V click "Overlay"
  $V wait "Widgets actifs"
  $V capture st-before
  ```
- **Widget et élo.**
  ```bash
  $V click "Summoners"
  $V fill "Tranche Elo méta" "Gold"
  ```
- **Champion pool.** Page `Pool`. Ajouter Ahri (suggestion, Entrée) et Zed (bouton), retirer Zed.
  ```bash
  $V click "Pool"
  $V fill "Ajouter un champion Mid" "ahr"
  $V press Enter
  $V wait "Mid 1"
  $V fill "Ajouter un champion Mid" "Zed"
  $V click "Ajouter" --nth 0
  $V wait "Mid 2"
  $V click "Retirer Zed"
  $V wait "Mid 1"
  ```
- **Raccourci.** Page `Réglages`. Réaffecter `F8` à `F9`, puis constater l'effet du raccourci global.
  ```bash
  $V click "Réglages"
  $V click "F8"
  $V wait "Appuyez…"
  $V press F9
  $V wait "Appuyez…" --gone
  $V wait "Overlay F9"
  $V hotkey F9
  $V log
  ```
  La dernière ligne du log contient `raccourci global déclenché action=ToggleOverlay`.
- **Clé IA.** Page `Réglages`. Valeur factice ; elle ne doit jamais apparaître dans `config.toml`.
  ```bash
  $V fill "Fournisseur IA" "Jev (TypeSafe AI)"
  $V fill "Coller la clé API" "verify-dummy-key"
  $V click "Enregistrer"
  $V wait "Active ("
  $V config
  $V click "Effacer"
  $V wait "Non configurée"
  $V fill "Fournisseur IA" "Désactivée (100 % Rust local)"
  ```
- **Persistance.** `eloBracket = "gold"`, `mid = ["Ahri"]`, `toggleOverlay = "F9"`, `enabledWidgets` sans `summoners`.
  ```bash
  $V config
  $V restart
  $V click "Pool"
  $V wait "Mid 1"
  $V controls
  $V capture st-restored
  ```
- **Navigation clavier.** Focus sur un bouton du rail, puis dans un champ : seul le premier change de page.
  ```bash
  $V click "Explorer" --in aside
  $V press Control+4
  $V text header
  $V press Control+2
  $V fill "Adversaire (optionnel)" "Zed"
  $V press Control+4
  $V text header
  ```
  Le premier `text header` commence par `POOL`, le second par `EXPLORER`.

## Gotchas

- `SCIO_MOCK=1` force la source active : `Source de données LoL` affiche quand même `live`, la valeur de config.
- Au tout premier lancement, `BDD patch : catalogue local intégré` reste affiché même après une synchronisation automatique réussie dans le log ; `restart` affiche le patch.
- Ne jamais saisir une vraie clé API. Ne jamais cliquer `Mettre à jour et redémarrer`.
- `Rechercher une mise à jour` contacte GitHub et est désactivé en partie.
- `config.toml` n'existe qu'après un premier réglage.
