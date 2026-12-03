# ARAM et Mayhem

En ARAM, Scio montre l'équilibrage du champion ; en Mayhem, il note les trois augments proposées, conseille de garder ou relancer et accepte une correction manuelle.

## Sub-features

- `am-modifiers` affiche les modificateurs ARAM.
- `am-offer` note trois augments et désigne la meilleure.
- `am-reroll` relance l'offre.
- `am-correct` remplace une augment proposée par recherche.
- `am-pick` ajoute une augment acquise.
- `am-ranking` classe les augments du champion.

## How to get to it (user POV)

- Entrer en ARAM ou Mayhem : page `Partie` (toast `Partie en cours`, `Ouvrir`) (scénarios `3. ARAM`, `4. Mayhem`).
- Widget `ARAM / Mayhem` de l'overlay en mode interactif.

## Driving it with scio-verify

Preconditions: baseline, scénario `Veille`.

- **ARAM.** Lux, hâte et dégâts modifiés.
  ```bash
  $V click "3. ARAM"
  $V wait "+70 Summoner Haste actif"
  $V wait "DGT -10%"
  $V capture am-aram --in main
  ```
- **Offre.** Jinx, trois augments, une seule `MEILLEUR`.
  ```bash
  $V click "4. Mayhem"
  $V wait "Meilleur"
  $V wait "Classement des augments pour Jinx"
  $V capture am-offer --in main
  ```
- **Choisir.** Ajouter la 1re augment aux acquises.
  ```bash
  $V click "Choisir" --nth 0
  $V capture am-picked
  ```
- **Corriger.** Remplacer l'offre n°1 au clavier.
  ```bash
  $V click "css=[title=\"Remplacer l'offre n°1\"]"
  $V fill "Corriger une offre…" "bras"
  $V wait "Brasier"
  $V press Enter
  $V capture am-corrected
  ```
- **Reroll.** La correction est abandonnée, le compteur passe de 2 à 1.
  ```bash
  $V click "Relance 2"
  $V controls | grep "Relance 1"
  $V capture am-rerolled
  ```
- **Overlay.** Même widget, en mode interactif.
  ```bash
  $V hotkey Alt+Shift+C
  $V controls --window overlay | grep "Relance 1"
  $V capture am-overlay --window overlay
  ```

## Gotchas

- Le bouton de relance porte une icône SVG et le seul chiffre : son nom accessible est `Relance <n>`. En page `Partie`, le classement des augments est sous le tableau des scores, dans la colonne qui défile.

- `Brasier` figure aussi dans le classement : prouver la correction par la capture de l'offre.
- Chaque fenêtre garde sa propre correction manuelle ; seul le reroll est partagé.
- La détection automatique (capture d'une bande d'écran + OCR Windows) est Windows uniquement ; les badges `★ MEILLEUR` remplacent le widget en mode verrouillé, y compris avec le scénario mock ; le widget complet revient en interactif.
- Les noms trouvables dépendent du catalogue : `claquettes` existe dans le catalogue intégré, pas dans celui du patch 16.23.1.
