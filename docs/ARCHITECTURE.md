# Scio — Architecture & Spécification Produit (v1)

> **Scio** est un compagnon desktop **strictement local, personnel et ultra-léger** pour *League of Legends* (Windows 10/11 en exécution, développable et testable sous Linux via un serveur Mock/Replay intégré).
> Son cœur différenciant : un **moteur décisionnel d'itemisation adaptative jusqu'au niveau des composants**, couplé à une **estimation temps réel de la différence d'or d'équipe** et à une **couche IA rapide optionnelle (Jev / TypeSafe AI)** ancrée sur la base de données d'items du patch en cours.

---

## 1. Périmètre, Modes & Principes Directeurs

### Modes de jeu supportés (v1)
- **Faille de l'invocateur** : Ranked Solo/Duo, Ranked Flex, Draft Normale.
- **Abîme hurlant** : ARAM classique et **ARAM du Chaos (*ARAM: Mayhem*)**.

### Phases couvertes (v1)
1. **Compagnon Champ Select** : fenêtre compagnon compacte séparée (mono-écran ou 2e écran, masquée automatiquement au lancement du chargement).
2. **Overlay In-Game** : fenêtre transparente unique ancrée sur `League of Legends.exe`, 100 % orientée **décision utile en match** (zéro clutter redondant avec le HUD de LoL — pas de KDA ni de KP affiché en jeu).

### Conformité Riot Games & Vanguard (zéro risque)
- **Zéro lecture/écriture mémoire**, **zéro injection DirectX/DLL** (LoL en mode *Sans bordure / Borderless*).
- **Sources locales exclusivement officielles** : LCU API locale (`127.0.0.1:<port>`) + Live Client Data API (`127.0.0.1:2999`).
- **Zéro automatisation** de matchmaking/draft (pas d'auto-accept, auto-pick ou auto-ban) et respect strict de l'anonymat en SoloQ.
- **Import de runes via LCU** déclenché uniquement sur **clic explicite** de l'utilisateur.
- **Aucune clé Riot Games API** requise en v1.

---

## 2. Stack Technique & Budget Performances

| Couche | Choix | Rôle |
| --- | --- | --- |
| **Desktop & Backend** | **Tauri v2 + Rust** | Daemon System Tray, machine à états (`Idle → Client → ChampSelect → InGame`), polling async LCU/Live Client, BDD items & moteur de scoring (< 1 ms), couche IA rapide multi-provider async, hooks fenêtres Win32. |
| **Frontend** | **SolidJS + TypeScript (Vite)** | Rendu réactif fin sans Virtual DOM, idéal pour les mises à jour de timers et d'inventaire à faible coût CPU. |
| **UI & Thème** | **Tailwind CSS v4 + DaisyUI v5** | Thème sombre sobre **« Scio Dark »**, police `tabular-nums`, opacité réglable par widget. |
| **Langue** | **Français (`fr_FR`)** | Interface FR et assets/noms d'items, champions et augments synchronisés sur la locale du client LoL. |
| **Persistance** | **JSON / TOML local + SQLite + Cache par patch** | Parties et notes de matchup (`memory.db`, écrite hors partie), config utilisateur, Champion Pool, positions des widgets en `%` relatifs, cache disque CommunityDragon/OP.GG, logs rotatifs. |
| **Packaging & CI** | **Installeur Windows NSIS (+ portable)** | Autostart Windows optionnel (off par défaut), workflow GitHub Actions de build Windows. |

### Règles strictes anti-chute de FPS
- **Une seule fenêtre overlay transparente** plein écran en jeu (jamais 1 fenêtre OS par widget).
- **Aucun `backdrop-filter: blur()`** sur l'overlay (fonds sombres semi-opaques uniquement).
- **Zéro modèle IA local lourd** (aucun LLM en VRAM pendant que LoL tourne) : le moteur déterministe tourne en Rust en < 1 ms, et l'IA rapide optionnelle (**Jev**) tourne hors-processus via HTTP asynchrone uniquement sur événements clés.
- **Ancrage dynamique Win32** : suivi du moniteur et du rectangle exact de `League of Legends.exe` (DPI-aware), masquage automatique pendant l'écran de chargement et **masquage instantané sur `Alt+Tab`**.

---

## 3. Compagnon Champ Select

- Détection automatique du **mode de jeu**, du **champion** et du **rôle** via le LCU.
- **Matchup & Counters** :
  - Détection automatique du vis-à-vis probable + correction manuelle en 1 clic.
  - Onglet **Counters** mettant en avant ton **Champion Pool personnel** (configurable par rôle).
- **Runes & Plan de Build** :
  - Bascule automatique sur les **runes spécifiques au matchup** + **import 1 clic** dans le client LoL (`/lol-perks/v1/...`).
  - Aperçu du Core Build, ordre des sorts (`Q/W/E/R`) et sorts d'invocateur recommandés.
- **ARAM & ARAM: Mayhem** :
  - Affichage des **modificateurs d'équilibrage ARAM** du champion (dégâts infligés/subis, soins, boucliers, ténacité, haste).
  - Classement des augments Mayhem du champion par rareté (aussi visible en jeu, et top 5 de la rareté proposée au survol de l'overlay).

---

## 4. Overlay In-Game (Épuré & Orienté Décision)

Contrairement aux overlays génériques qui surchargent l'écran avec des stats déjà visibles sur `Tab` (KDA, KP %), Scio n'affiche que les **4 blocs à forte valeur décisionnelle** :

### Widget 1 — Différence de Gold d'Équipe & Menace Adverse *(Tous modes)*
- **Différence de Gold d'équipe en direct** calculée à partir de la valeur exacte des inventaires équipés (Alliés vs Ennemis, ex. `+2 150g` / `-1 400g`), avec vue détaillée optionnelle de l'écart par vis-à-vis.
- **Barre de profil de dégâts ennemis pondérée par le lead réel** (ex. `68 % Magique • 27 % Physique • 5 % Brut`).
- **Badge Menace #1** : met en évidence le champion ennemi le plus dangereux à l'instant T (inventaire + niveau + snowball + scaling) et les alertes clés (`Anti-heal requis`, `Double Tank HP`, `Burst AP`).

### Widget 2 — Timers d'Objectifs Épiques avec Rappels *(Faille de l'invocateur)*
- Compte à rebours précis pour **Dragon / Âme**, **Larves du Néant (Voidgrubs)**, **Héraut de la Faille** et **Baron Nashor**.
- **Rappels pré-spawn** visuels (à `60s`, `30s`, `10s`) et signal sonore discret optionnel pour anticiper le tempo de back et la prise de vision.

### Widget 3 — Conseiller d'Itemisation Adaptative & Ordre des Composants *(Tous modes — Cœur de Scio)*
> Spécification complète dans [DECISION_ENGINE.md](./DECISION_ENGINE.md).
- **Ancrage sur le Core Build cohérent du champion** : le build de base conseillé (Slots 1–2) reste la colonne vertébrale, enrichi par les **winrates par slot** (Lolalytics / OP.GG) ; l'adaptation porte prioritairement sur les **bottes**, les **composants tampons** (*Anti-heal 800g*, *Hexdrinker*, *QSS*) et les **Slots 3–4–5** selon la menace adverse réelle.
- **Ordre prioritaire des composants** de l'item cible (ex. *Chapitre perdu* avant *Baguette explosive*, *Phage* avant *Gemme exaltante*, *Protège-bras du savant* avant *Baguette trop grosse*).
- **Panier optimal au back** calculé sur ton **or exact en poche (`currentGold`)**, tes composants déjà possédés et tes slots libres (ex. avec `1 450g` : *Hexdrinker + Balise de contrôle*).
- **Rappel discret d'ordre des sorts (`Q/W/E/R`)** intégré au moment des level-ups.
- **Affichage ultra-compact par défaut** (icônes + tag 3–4 mots + indice indicatif Jev, lisible en 0,5 s pendant un back) ; explication détaillée visible uniquement au survol / mode interactif (`Alt+Shift+C`).
- **Indicateur IA optionnel multi-provider (ultra-économe)** : affiché comme **second avis informatif** (et non décision impérative), compatible **Gemini Flash-Lite** (par défaut, Free Tier), **OpenAI-compatible** (Groq / Cerebras / OpenRouter) et **Jev** (TypeSafe AI), avec fallback 100 % local Rust.

### Widget 4 — Tracker Sorts d'Invocateur Ennemis *(Tous modes)*
- Calcul automatique du **cooldown réel** de chaque sort ennemi en tenant compte des **Bottes de lucidité**, de **Savoir cosmique (*Cosmic Insight*)** et du **+70 Summoner Haste en ARAM/Mayhem**.
- Interaction rapide : **clic gauche** démarre le timer (et l'annule s'il tourne) ; en mode interactif, **clic droit** annule et la **molette** ajuste de ±10 s.

### Widget 5 — Panneau ARAM / Mayhem & Conseiller d'Augments *(ARAM & Mayhem uniquement)*
- Modificateurs d'équilibrage ARAM du champion.
- **Correction rapide au clavier des 3 augments proposées** (secours si la détection automatique se trompe).
- **Détection automatique (Windows)** : `scio-core::augment_vision` localise les trois cartes par un profil 1-D de luminosité sur une bande de ~17 px (`locator`), lit les titres via `Windows.Media.Ocr` (`title`, `src-tauri/src/ocr.rs`) puis les rapproche du vocabulaire fermé FR+EN par distance d'édition (`lexicon`). `watch` suit l'offre (relances par carte, choix déduit de la carte survolée, écran masqué puis réaffiché). Aucune icône n'est comparée.
- **Notation & arbitrage par Jev (ou scoring local en fallback)** : compare les 3 augments proposées **+ l'option `Reroll`** en tenant compte de ton champion, de ton build en cours, de tes augments déjà acquises et de la compo adverse.

### Débrief post-game & mémoire locale
- `memory::recorder` garde la timeline en RAM (or par minute, achats, or non dépensé, composants tampons, objectifs, augments). Aucune écriture disque pendant la partie.
- Au retour client, le poller lit `/lol-end-of-game/v1/eog-stats-block` (repli sur le résultat `GameEnd` de la Live Client API après 60 s), puis `memory::store` écrit la partie dans `memory.db` et `memory::audit` en tire les repères et les constats. Remakes, parties personnalisées et contre bots ne sont pas enregistrés.
- L'historique LCU ne sert qu'à proposer le Champion Pool et compléter les winrates, sur clic explicite.

### Interactivité & Raccourcis Globaux (configurables)
- **Click-through permanent en mode verrouillé** : l'overlay ne change jamais de style Win32 au survol. Le curseur est suivi nativement (~20 Hz) face aux zones publiées par la WebView ; après ~0,1 s de survol, le widget déplie ses détails. Un clic gauche sur un widget survolé est relayé à la WebView (événement `scio://overlay-click`, qui clique le bouton sous le curseur) en plus d'être reçu par le jeu ; le clic droit, la molette et les déplacements ne sont jamais interceptés. Aucun changement tant qu'un bouton de souris est maintenu.
- **Impression bloquée** : Ctrl+P et `window.print` neutralisés dans les deux fenêtres, menu contextuel désactivé dans l'overlay, dès le chargement de la page (les réglages WebView2 équivalents ne s'appliqueraient qu'à la navigation suivante).
- `F8` : Afficher / Masquer l'overlay complet.
- `Alt+Shift+E` : Mode Édition (déplacer / redimensionner / régler l'opacité de chaque widget, positions sauvegardées en `%` relatifs).
- `Alt+Shift+C` : Déplie tous les widgets et active la saisie clavier (3 augments Mayhem), avec **re-verrouillage automatique** après action ou `Échap`.

---

## 5. Sources de Données & Mode Développement Linux

### Providers modulaires avec cache disque par patch
1. **Data Dragon / CommunityDragon (`fr_FR`)** : base complète de tous les items (recettes, prix, stats, passifs, règles de carte), champions, sorts et augments Mayhem.
2. **Snapshot méta quotidien publié par la CI (`meta-snapshot.json.gz`)** : généré et validé une fois par jour par `.github/workflows/meta-snapshot.yml` (`crates/scio-core/src/bin/meta-snapshot.rs`) puis publié sur la release dédiée `meta-snapshot`. En cas d'échec de validation (couverture insuffisante ou provider vide), le snapshot précédent reste en ligne. Ordre de résolution client (`meta/mod.rs`) : **cache disque frais → snapshot (`meta/snapshot.rs`, ignoré si schéma/patch incompatibles ou périmé) → scraping direct → fallback LCU**.
3. **OP.GG, Lolalytics & U.GG** *(alimentent le snapshot CI et servent de secours direct côté client)* :
   - **OP.GG** : runes par matchup, counters, core build de référence, ordre des sorts et augments Mayhem (sélecteur **Emerald+** / **Gold** / **All Ranks**).
   - **Lolalytics** : **Winrate & Pickrate par item et par slot** (Bottes, Slot 1, Slot 2, Slot 3, Slot 4, Slot 5) pour ancrer le scoring adaptatif sur la performance réelle du patch et éviter toute recommandation théorique faible.
   - **U.GG** : secours si OP.GG est indisponible.
4. **Fallback automatique LCU + presets locaux** : garantit un fonctionnement dégradé propre même si le snapshot et les providers externes sont indisponibles.
5. **Couche IA Rapide Multi-Provider** *(optionnelle, ultra-économe)* :
   - **Gemini Flash-Lite** *(par défaut — Free Tier Google AI Studio, `response_schema` JSON strict + micro-raison FR)*.
   - **OpenAI-compatible** *(Groq / Cerebras / OpenRouter — URL, modèle et clé configurables)*.
   - **Jev (TypeSafe AI)** *(option System One à probabilités calibrées)*.
   - Budget strict (~6–8 appels/partie max) et **fallback instantané 0 ms** sur le moteur Rust local si désactivée/offline.

### Serveur Mock / Replay Rust (Développement sous Linux)
Permet de développer et tester **100 % de l'application sous Linux** sans lancer le client Windows :
1. **Scénario 1 — Champ Select Ranked** (draft complet, détection vis-à-vis, import runes simulé).
2. **Scénario 2 — In-Game Faille** (évolution dynamique de l'or, ennemis snowball/hybrides, spawns d'objectifs, tests de back avec différents montants d'or).
3. **Scénario 3 — ARAM classique** (buffs ARAM, +70 Summoner Haste, itemisation adaptée).
4. **Scénario 4 — ARAM du Chaos (Mayhem)** (tirage de 3 augments, synergies multi-augments, décision de Reroll).

---

## 6. Architecture Logicielle Cible

```text
scio/
├── docs/
│   ├── ARCHITECTURE.md          # Ce document (spécification globale)
│   └── DECISION_ENGINE.md       # Spécification détaillée BDD items, algo & Jev
├── src-tauri/                   # Backend Rust (Tauri v2)
│   └── src/
│       ├── lcu/                 # Connexion lockfile, Champ Select, import runes
│       ├── live_client/         # Polling 127.0.0.1:2999 (allgamedata + events)
│       ├── mock/                # Serveur Mock / Replay (4 scénarios Linux/dev)
│       ├── data/                # Sync & cache BDD Items, Champions, Augments (CDragon/DDragon/OP.GG)
│       ├── engine/              # Cœur décisionnel local (< 1 ms)
│       │   ├── gold.rs          # Team Gold Diff (équipé + estimation)
│       │   ├── threat.rs        # Threat Score & profil de dégâts dynamique
│       │   ├── items.rs         # Scoring items complets + bottes + sitting components
│       │   ├── components.rs    # Arbre de composants priorisé + panier de back optimal
│       │   └── timers.rs        # Objectifs épiques + rappels + CD summoners exacts
│       ├── memory/              # Mémoire locale : timeline RAM, audit, SQLite
│       ├── ai/                  # Couche décisionnelle rapide (trait DecisionAdvisor + Jev)
│       ├── window/              # Ancrage Win32, DPI, click-through, Alt+Tab, tray
│       └── state.rs             # Machine à états & diffusion events vers SolidJS
└── src/                         # Frontend SolidJS + TypeScript + Tailwind v4 + DaisyUI v5
    ├── champ-select/            # Fenêtre compagnon Champ Select
    ├── overlay/                 # Fenêtre overlay unique (widgets indépendants)
    ├── settings/                # Paramètres (Champion Pool, raccourcis, clé Jev, opacités)
    └── shared/                  # Types partagés, thème Scio Dark, stores réactifs
```

---

## 7. Roadmap Post-v1
- **v1.5** : OCR local Windows déclenché par raccourci pour lire automatiquement les 3 cartes d'augments en ARAM: Mayhem ; historique des décisions de build en fin de partie.
- **v2** : Intégration optionnelle d'une clé Riot Games API.
