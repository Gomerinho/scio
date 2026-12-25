<img src="assets/icon.svg" width="64" height="64" alt="Scio">

# Scio

**Scio** est un compagnon desktop **strictement local, personnel et ultra-léger** pour *League of Legends* (Windows 10/11), pensé pour fournir uniquement des informations décisionnelles utiles sans surcharger l'écran ni impacter les FPS.

## Fonctionnalités

- **Compagnon Champ Select** : détection automatique du mode de jeu, du champion, du rôle et du vis-à-vis probable (corrigeable en 1 clic), counters filtrés sur votre **Champion Pool** personnel, runes de matchup avec **import en 1 clic** dans le client LoL (sur clic explicite uniquement), set d'items importé automatiquement pour le champion final (suit les échanges ARAM), modificateurs ARAM et synergies d'augments *ARAM: Mayhem*.
- **Overlay In-Game épuré (1 fenêtre transparente unique)** :
  - **Différence d'or d'équipe & Menace #1** : écart d'or calculé sur les inventaires réels, profil de dégâts ennemis pondéré et alertes prioritaires (*Anti-heal*, *Double Tank HP*, *Burst AP*).
  - **Arbitrage global du HUD adaptatif** : met en avant un seul conseil prioritaire à la fois dans son widget (danger immédiat, objectif < 60 s, spike ou back, menace d'itemisation) avec anti-clignotement 5 s et atténue le reste.
  - **Timers d'objectifs épiques** *(Faille de l'invocateur)* : Dragon / Âme, Larves du Néant, Héraut de la Faille et Baron Nashor avec rappels visuels à `60s`, `30s` et `10s` et alerte sonore discrète optionnelle.
  - **Copilote de tempo** : fenêtre de back avant le prochain objectif, alertes éphémères sur les spikes ennemis (niveau 6/11/16, Zhonya, QSS, anti-soin, légendaires), badge `+Q/W/E/R` pour le point de compétence non dépensé, timers des inhibiteurs et des buffs Baron / Ancestral.
  - **Conseiller d'itemisation adaptative & panier au back** : ancrage sur le Core Build + winrates par slot, ordre prioritaire des composants et panier optimal calculé sur votre or exact en poche.
  - **Tracker des sorts d'invocateur ennemis** : calcul automatique des cooldowns réels (Bottes de lucidité, Savoir cosmique, +70 Haste en ARAM/Mayhem), clic gauche pour démarrer ou annuler (clic droit et molette en mode interactif).
  - **ARAM & ARAM: Mayhem** : modificateurs d'équilibrage du champion et aide au choix parmi 3 augments (+ décision *Reroll*), notés d'après le winrate OP.GG de l'augment sur le champion, avec classement complet par rareté. Les augments proposés sont **détectés automatiquement** : une fine bande de l'écran de jeu est capturée (sans lecture mémoire) pour repérer les trois cartes, puis leurs titres sont lus par la reconnaissance de texte intégrée à Windows (FR et EN) et rapprochés des noms officiels du patch. Un badge « ★ MEILLEUR » est affiché au-dessus de chaque carte, avec les relances gratuites conseillées (chaque carte a la sienne). L'augment choisi est déduit de la carte survolée au moment du clic. La saisie manuelle reste disponible en secours.
- **Débrief & mémoire locale** : après chaque partie, une fiche en 10 secondes (courbe d'écart d'or annotée, 2 à 3 constats factuels, achats comparés au plan Scio, synthèse IA optionnelle en un seul appel). Notes personnelles par matchup, réaffichées en Champ Select et pendant les 2 premières minutes. Winrates personnels par champion, matchup, page de build et augment Mayhem, et Champion Pool proposé depuis l'historique du client LoL. Tout reste dans une base SQLite locale, écrite uniquement hors partie.
- **System Tray & instance unique** : fermer la fenêtre principale masque Scio dans la zone de notification Windows. Un clic sur l'icône, *« Ouvrir Scio »* ou une relance de l'exécutable réaffiche la fenêtre existante sans dupliquer le processus.
- **Conforme Riot Games & Vanguard** : aucune lecture/écriture mémoire, aucune injection DirectX/DLL, aucune automatisation de draft ou matchmaking, aucune clé API Riot requise. Scio utilise uniquement l'API LCU locale, la Live Client Data API (`127.0.0.1:2999`) et, en *ARAM: Mayhem*, la capture d'une bande de l'écran de jeu et la reconnaissance de texte Windows pour lire les augments.

---

## Installation (Windows 10/11)

Téléchargez la dernière version depuis la page **GitHub Releases** :

### 1. Installeur NSIS (recommandé)
- Exécutez `Scio_<version>_x64-setup.exe`.
- Installation par utilisateur (`currentUser`, aucun droit administrateur requis).
- Le runtime **Microsoft Edge WebView2** est installé automatiquement s'il est absent.
- Le démarrage automatique avec Windows est **désactivé par défaut** et peut être activé dans *Paramètres* (lance Scio discrètement dans le System Tray avec `--minimized`).

### 2. Archive portable (`.zip`)
- Décompressez `Scio_<version>_x64_portable.zip` dans le dossier de votre choix puis lancez `Scio.exe`.
- Requiert **Microsoft Edge WebView2 Runtime** (déjà préinstallé sur Windows 11 et sur la majorité des installations Windows 10 à jour).
- Pas de mise à jour automatique : téléchargez la nouvelle archive depuis GitHub Releases.

### Mises à jour automatiques (installeur NSIS)
- Au démarrage (option désactivable dans *Paramètres → Mises à jour*) et via le bouton *« Rechercher une mise à jour »*, Scio interroge `latest.json` de la dernière GitHub Release (les pré-releases sont ignorées).
- Un bandeau propose *« Mettre à jour et redémarrer »* : l'installeur est téléchargé, sa signature Ed25519 vérifiée, puis installé en mode passif (sans UAC) avant de relancer Scio.
- **Jamais en partie** : aucune vérification, aucun téléchargement ni redémarrage pendant le Champ Select ou une partie ; l'installation attend le retour au client.
- La configuration (`config.toml`, Champion Pool, `ai_secrets.json`) vit dans `%APPDATA%` et est conservée.

> **Note SmartScreen & intégrité** : tant que la signature SignPath n'est pas configurée (voir *Signature Windows*), les binaires publiés ne sont pas signés Authenticode ; Windows SmartScreen peut afficher un avertissement au premier lancement (*Informations complémentaires → Exécuter quand même*). Un fichier `SHA256SUMS.txt` est joint à chaque release pour vérifier l'empreinte des archives.

### Données locales sous Windows
- Configuration & clés chiffrées : `%APPDATA%\dev.gomerinho.scio\` (`config.toml`, `ai_secrets.json`) et mémoire des parties et notes (`memory.db`).
- Cache de patch (Data Dragon / CommunityDragon / méta) & logs rotatifs : `%LOCALAPPDATA%\dev.gomerinho.scio\`.

---

## Prérequis League of Legends (*Mode Sans bordure*)

Pour que l'overlay s'affiche au-dessus du jeu sans aucune injection DirectX :

1. Dans League of Legends, ouvrez **Paramètres → Vidéo → Mode Fenêtre**.
2. Sélectionnez **Sans bordure (*Borderless*)** (ou *Fenêtré*). Le mode *Plein écran exclusif* bloque les fenêtres Windows par-dessus le rendu du jeu.

Scio détecte automatiquement la fenêtre `League of Legends.exe` (multi-écrans et DPI Windows pris en charge), masque l'overlay pendant l'écran de chargement et le masque instantanément sur `Alt+Tab`. Un chemin `lockfile` LCU manuel peut être renseigné dans *Paramètres* si votre installation LoL est atypique.

---

## Raccourcis globaux

Par défaut, l'overlay laisse passer les clics vers le jeu. **Survoler un widget** (~0,1 s) affiche ses détails ; un clic gauche sur un sort d'invocateur, un item ou un augment est relayé au widget (le jeu le reçoit aussi, sans perdre le focus). Le clic droit, la molette et un bouton maintenu (déplacement, caméra) ne sont jamais interceptés ; pour le clic droit et la molette, utiliser le mode interactif. Tous les raccourcis sont personnalisables dans *Paramètres → Raccourcis globaux* :

| Raccourci par défaut | Action |
| --- | --- |
| `F8` | Afficher / Masquer l'overlay complet |
| `Alt+Shift+E` | **Mode Édition** : déplacer, redimensionner et ajuster l'opacité de chaque widget (sauvegardé en `%` relatifs) |
| `Alt+Shift+C` | **Mode Interactif** : déplie tous les widgets et permet de corriger au clavier les 3 augments Mayhem (re-verrouillage automatique ou via `Échap`) |

---

## Configuration IA optionnelle (Second Avis)

La couche IA est **désactivée par défaut** : le moteur décisionnel Rust local fonctionne intégralement hors-ligne en moins de 1 ms sans aucune clé API.

Si vous souhaitez un second avis contextuel (items ou augments Mayhem), activez un fournisseur dans *Paramètres → Couche IA Rapide* :

- **Gemini Flash-Lite** (`gemini-2.5-flash-lite`) — compatible Google AI Studio Free Tier.
- **OpenAI-compatible** — ex. Groq (`https://api.groq.com/openai/v1`, `llama-3.3-70b-versatile`), Cerebras, OpenRouter ou un endpoint loopback local (`http://127.0.0.1:...`).
- **Jev (TypeSafe AI)** (`jev-1`, `https://api.typesafe.ai/v1/systemone`).

Le budget est plafonné (2 à 12 appels par partie, 8 par défaut) avec bascule instantanée sur le moteur local en cas d'erreur ou de dépassement.

### Sécurité des clés API
- Les clés API ne sont **jamais** enregistrées dans `config.toml`.
- Sous **Windows**, les clés sont chiffrées via **Windows DPAPI** (lié à votre session utilisateur Windows) dans `ai_secrets.json`, avec migration transparente si un ancien fichier en clair existe déjà.
- Sous **Linux** (développement), le fichier local est écrit atomiquement avec les permissions restreintes `0600`.

---

## Développement Linux & Mode Mock / Replay

Scio est intégralement développable et testable sous Linux sans client League of Legends grâce au moteur **Mock / Replay** intégré (4 scénarios : *Champ Select Ranked*, *In-Game Faille*, *ARAM classique* et *ARAM: Mayhem*).

### Prérequis Linux
- Rust (toolchain stable avec `rustfmt` et `clippy`), Node.js 24+, pnpm 12+.
- Dépendances système Tauri v2 / WebKitGTK (Debian/Ubuntu) :
  ```bash
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
    librsvg2-dev patchelf libxtst-dev
  ```

### Commandes principales
```bash
pnpm install

# Application desktop complète (basculer en mode « Serveur Mock / Replay » dans Paramètres)
pnpm tauri:dev

# Itération navigateur rapide : serveur HTTP Mock (127.0.0.1:1421) + frontend Vite (:1420)
pnpm dev:mock
pnpm dev

# Itération rapide sur le cœur Rust (sans dépendance Tauri/GTK)
pnpm lint:core && pnpm test:core

# Suite complète de vérification (policy, typecheck, oxlint, clippy, tests Rust, build)
pnpm check

# Smoke test GUI réel GTK/WebKitGTK sous Xvfb
pnpm smoke:tauri
```

### Enregistrement & Rejeu de parties réelles
L'enregistrement est désactivé par défaut. Pour l'activer sous Windows, choisissez un dossier dans l'invite de commandes (`cmd`), puis relancez Scio :

```bat
setx SCIO_REPLAY_DIR "%LOCALAPPDATA%\dev.gomerinho.scio\replays"
```

Au premier lancement d'une version sans enregistrement automatique, Scio supprime une seule fois les anciens fichiers `replay-*.jsonl.gz` de ce dossier par défaut, sauf si `SCIO_REPLAY_DIR` est déjà défini.

Pendant chaque vraie partie (du Champ Select jusqu'à la fin de partie), Scio enregistre alors dans ce dossier les réponses `GET` brutes du client LoL (LCU et Live Client Data API — sans écritures, sans en-têtes ni mot de passe du lockfile) sous forme de fichiers `.jsonl.gz` strictement locaux (les 20 dernières sessions sont conservées).

Sous Linux, copiez un fichier dans `~/.local/share/dev.gomerinho.scio/replays/` (ou pointez `SCIO_REPLAY_DIR`) puis rejouez-le :

```bash
# Rejouer le dernier enregistrement local (vitesse réglable avec --speed)
pnpm replay -- --speed 2

# Rejouer un fichier précis (ex. l'enregistrement anonymisé de référence)
cargo run -q -p scio-core --bin mock-server -- \
  --replay crates/scio-core/tests/fixtures/replays/sample-rift.jsonl.gz --speed 1
```

Le serveur répond sur `127.0.0.1:1421` aux routes de l'interface navigateur (`pnpm dev`) ainsi qu'aux endpoints LCU et Live Client Data (utilisables directement par `pnpm tauri:dev` avec `SCIO_MOCK=0 SCIO_LIVE_CLIENT_URL=http://127.0.0.1:1421 SCIO_LCU_LOCKFILE=/tmp/scio-replay.lockfile`).

### Publication d'une GitHub Release
Pousser un tag `v*` (ex. `git tag v0.1.0 && git push origin v0.1.0`) exécute la CI complète (Linux + Windows), génère l'installeur NSIS, l'archive portable `.zip` (embarquant ce `README.md`) et `SHA256SUMS.txt`, puis publie automatiquement la GitHub Release.

#### Signature des mises à jour
La clé publique Ed25519 est dans `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). La clé privée n'est **jamais** versionnée ; elle est fournie à la CI via deux secrets GitHub Actions :

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY --env release < ~/.tauri/scio.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release < ~/.tauri/scio.key.password
```

- Les secrets sont des secrets de l'environnement GitHub `release`, limité aux tags `v*` : seules les releases signent ; PR et branches construisent sans signature.
- Avec le secret, le job Windows produit `Scio_<version>_x64-setup.exe.sig` et le job `release` publie `latest.json` (version, notes, `pub_date`, URL et signature de l'installeur).
- Sur une PR ou un push sur `main`, l'installeur n'est construit que si le packaging change (sur `main`, les dépendances aussi, pour garder le cache des tags ; un simple bump de version ne compte pas).
- Sans secret (PR, branches), l'installeur est construit sans artefacts de mise à jour ; un tag `v*` sans secret échoue volontairement.
- Build local signé : `TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/scio.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/scio.key.password)" pnpm tauri:build`. Sans clé : `pnpm tauri:build --config '{"bundle":{"createUpdaterArtifacts":false}}'`.
- Perdre la clé privée empêche toute mise à jour des installations existantes : sauvegardez-la hors du dépôt.

#### Signature Windows (SignPath)
La signature Authenticode passe par [SignPath Foundation](https://signpath.org) (gratuit pour l'open source). Elle s'active seule sur les tags `v*` quand la variable `SIGNPATH_ORGANIZATION_ID` existe :

```bash
gh variable set SIGNPATH_ORGANIZATION_ID --env release --body "<id>"
gh variable set SIGNPATH_PROJECT_SLUG --env release --body "scio"
gh variable set SIGNPATH_SIGNING_POLICY_SLUG --env release --body "release-signing"
gh secret set SIGNPATH_API_TOKEN --env release
```

- L'artefact soumis contient `scio.exe` (archive portable) et `bundle/nsis/*-setup.exe` ; la configuration d'artefact SignPath doit signer ces deux PE.
- Après signature, le job remplace les binaires, vérifie la signature de l'installeur, puis régénère `*-setup.exe.sig` : la signature Ed25519 de mise à jour porte sur l'installeur signé.
- Limite : `scio.exe` embarqué *dans* l'installeur NSIS reste non signé (SignPath ne signe pas l'intérieur d'un NSIS).

---

## Licence & mentions légales
- Code distribué sous licence [MIT](LICENSE).
- Scio isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
