# Scio — Moteur Décisionnel : BDD Items, Itemisation Adaptative, Composants & Couche IA

Ce document spécifie le **cœur différenciant de Scio** : comment transformer les données brutes de la `Live Client Data API` (`127.0.0.1:2999/liveclientdata/allgamedata`) en **décisions d'achat actionnables à la seconde** — jusqu'à l'ordre exact des composants à acheter au back — tout en restant 100 % conforme Riot/Vanguard et sans chute de FPS.

---

## 1. Vue d'ensemble de l'architecture hybride (2 couches)

```text
Live Client API (1 Hz) ──► État Normalisé du Match (Rust)
                                │
         ┌──────────────────────┴──────────────────────┐
         ▼                                             ▼
[Couche 1 : Moteur Rust Local (< 1 ms)]     [Couche 2 : IA Rapide (Optionnel)]
• BDD complète des items du patch (CDragon)  • Gemini Flash-Lite / Groq / Jev
• Core Build (OP.GG) + WR par slot (Lolal.)  • Déclenchée sur événements clés
• Team Gold Diff (inventaires exacts)          (back ≥ 800g, tirage 3 augments)
• Threat Score & profil AD/AP pondéré        • Budget strict (6–8 appels/game)
• Scoring items + Bottes + Sitting Comp.     • Reçoit le JSON compact + Top 5
• Arbre de composants priorisé                 candidats avec leurs VRAIES stats
• Solveur « Panier exact au back »           • Second avis informatif (item,
                                               win-con, Mayhem Augment/Reroll)
         │                                             │
         └──────────────────────┬──────────────────────┘
                                ▼
              Fusion & Affichage Indicatif (Rust)
                                │
                                ▼
               Overlay SolidJS (compact, 0,5 s de lecture)
```

### Principe fondamental : Grounding strict
- **Rust détient la vérité du patch** : prix, recettes (`from`/`into`), stats, règles d'exclusivité, disponibilité par carte (Faille vs ARAM), or actuel, slots libres.
- **La couche IA ne devine jamais un patch** : elle ne choisit que parmi des options **pré-validées et enrichies** par notre base de données d'items/augments à jour, et reste un **second avis informatif**.
- **Autonomie complète** : sans clé API, hors-ligne ou budget atteint, la **Couche 1 Rust** délivre 100 % des fonctionnalités instantanément.

---

## 2. Base de Données Complète des Items (Auto-synchronisée par patch)

### 2.1 Pipeline d'ingestion & cache par patch
À chaque démarrage (ou changement de version détecté via Data Dragon / LCU) :
1. Téléchargement des données officielles du patch actif (`fr_FR`) :
   - **Data Dragon** (`item.json`, `championFull.json`) + **CommunityDragon** (`items.json`, données ARAM/Mayhem & augments).
2. Compilation en un index local rapide (`item_db_<patch>.json`) mis en cache sur disque.
3. Fusion avec une petite table curée et versionnée dans Scio (`rules/item_semantics.toml`, ~200 lignes) qui capture ce que les champs JSON bruts décrivent mal : groupes d'exclusivité, tags de passifs complexes et profils de puissance des composants épiques.

### 2.2 Schéma d'un Item dans Scio

```rust
pub struct ItemEntry {
    pub id: u32,
    pub name: String,                  // Localisé fr_FR
    pub tier: ItemTier,                // Starter | Basic | Epic | Legendary | Boots | Consumable
    pub gold: ItemGold,                // { base, total, sell, purchasable }
    pub maps: MapMask,                 // SummonersRift (11), HowlingAbyss (12)
    pub from: Vec<u32>,                // Recette directe (composants requis)
    pub into: Vec<u32>,                // Upgrades possibles
    pub stats: NormalizedStats,        // AD, AP, HP, Armor, MR, AS, Crit, AH, Lethality, Pen%, MS, Mana, Omnivamp, Lifesteal...
    pub exclusivity: Vec<ExclusivityGroup>, // Lifeline, LastWhisper, Blight, Hydra, Tear, Boots, Spellblade, Immolate...
    pub tags: Vec<FunctionalTag>,      // anti_heal, anti_shield, anti_hp_tank, anti_burst_ad, anti_burst_ap, anti_cc, stasis, ...
    pub passive_summary: String,       // Résumé 1 ligne factuel (injecté dans le contexte Jev)
    pub component_spike_score: f32,    // Valeur de spike immédiat pour les composants épiques (ex: Lost Chapter, Sheen, Hexdrinker)
}
```

### 2.3 Règles d'exclusivité garanties à 100 %
Le moteur n'autorise jamais une recommandation impossible à acheter en jeu :
- **Unicité** : pas de doublon d'un item déjà possédé (hors consommables/composants empilables).
- **Groupes mutuellement exclusifs** : `Boots` (1), `Lifeline` (*Maw / Sterak / Arc-bouclier*), `LastWhisper` (*Dominik / Rappel mortel / Serylda / Couperet*), `Blight` (*Bâton du vide / Cryptbloom / Terminus*), `Hydra`, `Tear`, `Immolate`, `Support`, `Jungle`.
- **Filtrage par carte** : seuls les items achetables sur la carte en cours (`CLASSIC` vs `ARAM`/`KIWI`) sont candidats.

---

## 3. Différence de Gold d'Équipe (`Team Gold Diff`)

### Ce que la Live Client API fournit exactement
La Live Client Data API donne l'inventaire complet des 10 joueurs, mais ne donne le `currentGold` non dépensé que pour **ton** champion. Pour éviter tout chiffre fantaisiste, Scio sépare clairement deux grandeurs :

1. **Différence de Gold Équipé (chiffre principal affiché — exact à 100 %)** :
   $$\text{EquippedGold}(p) = \sum_{i \in \text{inventory}(p)} \text{ItemDB}[i].\text{gold.total}$$
   *(Hors trinkets gratuits et items de quête à coût nul ; les potions/balises sont incluses ou configurables).*
   $$\text{TeamGoldDiff} = \sum_{p \in \text{Alliés}} \text{EquippedGold}(p) - \sum_{e \in \text{Ennemis}} \text{EquippedGold}(e)$$
   **Pourquoi c'est supérieur en combat** : 2 000g non dépensés en poche chez l'ennemi ne lui donnent **aucune stat** dans le fight qui arrive dans 10 secondes. Le Gold Équipé mesure exactement le **différentiel de puissance réelle sur la carte**.

2. **Indicateur d'Or Non Dépensé Estimé *(optionnel en détail/tooltip)*** :
   En croisant `CS`, `Kills`, `Assists`, `gameTime` et l'or déjà dépensé en inventaire, Scio estime si un adversaire est probablement assis sur un gros back imminent (ex. *« Attention : Jinx a probablement ~1 900g non dépensés »*).

3. **Différentiel par vis-à-vis** :
   En mode Faille, Scio calcule aussi ton écart de gold équipé contre ton vis-à-vis direct (ex. `Toi vs Ahri : -650g`), utile pour savoir si tu dois jouer un **build snowball** ou un **pivot défensif**.

---

## 4. Moteur de Menaces Dynamique (`Threat Engine`)

Les overlays classiques se basent sur le profil théorique des 5 champions ennemis. Scio recalcule la menace réelle en temps réel.

### 4.1 Threat Score individuel par ennemi
Pour chaque champion ennemi $e$ :

$$\text{Threat}(e) = w_{\text{gold}} \cdot \text{RelGold}(e) + w_{\text{lvl}} \cdot \text{RelLevel}(e) + w_{\text{kda}} \cdot \text{Snowball}(e) + w_{\text{scale}} \cdot \text{ScalingFactor}(e, t)$$

- **$\text{RelGold}(e)$** : or équipé de $e$ par rapport à la moyenne de la partie (un ennemi à +2 500g pèse massivement dans la pondération).
- **$\text{RelLevel}(e)$** : avance de niveau (~1 niveau ≈ 550g de stats brutes + rang de sort).
- **$\text{Snowball}(e)$** : dynamique récente (kills / séries de kills / faible nombre de morts).
- **$\text{ScalingFactor}(e, t)$** : courbe Early / Mid / Late du champion selon `gameTime` $t$ et niveau (ex. Kayle, Kassadin, Smolder, Veigar, Aurelion Sol, Jinx montent en poids à partir du mid/late même avec un early neutre).

### 4.2 Détection dynamique du type de build ennemi (anti-piège champions hybrides)
Plutôt que de supposer qu'une Kai'Sa est 100 % AD ou qu'un Volibear est Tank, Scio fusionne :
- Le **profil de dégâts natif** du champion (`base_ad`, `base_ap`, `base_true`).
- Les **stats réellement achetées** dans son inventaire actuel (AP, AD, Crit, Lethality, HP, Armor, MR, Soins/Omnivamp).

Résultat : si une Kai'Sa achète *Poignard de Statikk + Dent de Nashor + Zhonya*, son profil bascule automatiquement en **majorité Magique**.

### 4.3 Vecteur de Menaces Global de l'Équipe Ennemie
Agrégation des 5 ennemis pondérée par leur `Threat(e)` normalisé ($\sum p_e = 1$) :

```rust
pub struct EnemyThreatProfile {
    pub magic_share: f32,        // 0.0..1.0 (pondéré par le Threat Score)
    pub physical_share: f32,     // 0.0..1.0
    pub true_share: f32,         // 0.0..1.0
    pub burst_ad: f32,           // Assassins / Lethality fed
    pub burst_ap: f32,           // Mages burst / assassins AP fed
    pub crit_dps: f32,           // ADC crit / Yasuo / Yone / Tryndamere
    pub hp_stacking: f32,        // Ennemis empilant des PV (Heartsteel, Warmog, bruisers HP)
    pub armor_stacking: f32,     // Nombre & poids des ennemis > seuil d'armure
    pub mr_stacking: f32,        // Nombre & poids des ennemis > seuil de RM
    pub healing: f32,            // Kits + items de soin (Aatrox, Soraka, Sylas, Briar, Sundered Sky...)
    pub shielding: f32,          // Enchanteurs + boucliers lourds (Lulu, Karma, Sett, Sterak, Seraph...)
    pub hard_cc: f32,            // CC durs / suppressions (Malzahar, Leona, Nautilus, Lissandra...)
    pub poke: f32,               // Menace longue portée (Xerath, Lux, Jayce, Varus...)
    pub primary_threat: EnemySummary,   // Menace #1 identifiée
    pub secondary_threat: EnemySummary, // Menace #2
}
```

---

## 5. Algorithme d'Itemisation Adaptative (Items Complets + Composants Tampons)

### 5.1 Pool d'items candidats & ancrage sur le Core Build du champion
La cohérence du build passe avant tout : on ne casse jamais l'identité du champion. Le moteur construit son pool candidat à partir de **3 sources hiérarchisées** :
1. **Build Core de référence (OP.GG + Lolalytics)** : le 1er et le 2e item Core du champion restent la colonne vertébrale par défaut (cohérence de kit et de power spike).
2. **Statistiques réelles par slot (Lolalytics — Winrate & Pickrate)** : pour chaque slot (`Boots`, `Slot 1` à `Slot 5`), chaque item candidat reçoit un **prior statistique `SlotWRPrior(champ, slot, item)`** pondéré par le volume de parties (lissage bayésien pour éviter le biais d'un item à 65 % WR sur 12 parties). Cela garantit que Scio privilégie des items **réellement performants sur ce champion dans ce patch**.
3. **Candidats situationnels de la BDD complète** compatibles avec la classe & les ratios du champion (pour les cas extrêmes type QSS ou anti-shield peu joués mais vitaux dans un match précis), toujours filtrés par carte, inventaire et exclusivités.

### 5.2 Scoring du prochain item complet (Core cohérent + Adaptation ciblée)
Le poids entre **Core / Winrate réel du slot** et **Réponse Adaptative aux Menaces** évolue progressivement pour garder un build cohérent :

| Slot cible | Poids Core + WR Slot (Lolalytics/OP.GG) | Poids Réponse aux Menaces | Logique métier |
| --- | --- | --- | --- |
| **Slot 1** | **90 %** | **10 %** | Build Core conseillé du champion préservé (zéro dérive). |
| **Slot 2** | **75 %** | **25 %** | Core conseillé par défaut ; ajustement uniquement entre 2 variantes Core viables (ou composant tampon temporaire si urgence). |
| **Slots 3, 4, 5** | **40 %** | **60 %** | **Cœur de l'adaptation** : pénétration % si armor/MR stack, anti-HP si tanks, anti-burst/stasis si assassin fed, anti-heal/anti-shield selon seuils — tout en restant ancré sur les items à bon WR pour ce champion. |
| **Bottes** | **25 %** | **75 %** | Adaptation directe dès le début de partie : *Coques en acier* (crit/AA/AD) vs *Sandales de Mercure* (hard CC + AP) vs *Célérité* (slows/kiting) vs *Bottes offensives* (Lucidité / Sorcier / Berserker). |

Pour chaque item candidat $i$ au slot $s$ :
$$\text{Score}(i, s) = \alpha_{s} \cdot \text{CoreAndSlotWR}(i, s) + (1 - \alpha_{s}) \cdot \text{ThreatMatch}(i, \text{Profile}) + \text{ProgressBonus}(i)$$

- **$\text{CoreAndSlotWR}(i, s)$** : combine l'appartenance au Core conseillé du champion (OP.GG) et le **Winrate lissé du slot sur Lolalytics** (avec fallback sur OP.GG / profil de classe si Lolalytics est indisponible).
- **$\text{ThreatMatch}$** : produit scalaire entre les `FunctionalTag` / stats défensives-offensives de l'item et le vecteur `EnemyThreatProfile`, avec bonus quand un item résout **2 problèmes à la fois** (ex. *Rappel mortel* quand il y a **Armure + Soin**, ou *Tourment de Liandry* quand il y a **HP stacking**).
- **$\text{ProgressBonus}(i)$** : valorise un item dont tu possèdes déjà un composant clé (évite de changer de cap à 400g de la complétion, sauf urgence majeure).
- **Explication courte (affichage ultra-compact)** : traduite en 3–4 mots lisibles en 0,5 s (ex. `68% AP • Syndra 6/1`, `WR 54% • 2 Tanks`, `Soin + Armure`), le détail complet n'apparaissant qu'au survol ou via `Alt+Shift+C`.

### 5.3 Détection des « Sitting Components » (Composants Tampons)
Un joueur expérimenté n'attend pas son 3e item complet pour contrer une menace immédiate. Scio évalue en parallèle les composants tampons à fort impact :

| Composant tampon | Coût | Déclencheur principal | Comportement recommandé |
| --- | --- | --- | --- |
| **Marque du bourreau / Orbe de l'oubli / Armure roncière** | 800g | `healing >= seuil` dès la phase de lane ou mid-game | Acheter le composant 800g, **puis revenir finir le Core**, upgrader en 4e/5e item. |
| **Hexdrinker** | 1 300g | Menace AP burst fed (ou lane perdue vs AP burst) sur champion AD | Acheter *Hexdrinker* tôt, finir *Maw* plus tard si la menace reste dominante. |
| **Protège-bras du savant (Seeker's)** | 1 600g | Menace AD/Assassin fed sur mage AP | Prioriser le composant *Stase* avant les autres composants de *Zhonya* (voire avant de finir le 2e item). |
| **Ceinture de mercure (QSS)** | 1 300g | Suppression / CC point-and-click critique (Malzahar, Skarner, Warwick, Mordekaiser…) | Recommandation dédiée dès le niveau 6–11 si tu es cible prioritaire. |
| **Larme de la déesse / Chapitre perdu** | 400g / 1 200g | Champion mana-hungry en early | Priorisé sur le 1er ou 2e back. |

---

## 6. Priorisation de l'Ordre des Composants & Panier Optimal au Back

C'est la partie qui répond directement à : **« Je back avec 1 350g, qu'est-ce que j'achète exactement et dans quel ordre ? »**

### 6.1 Arbre de composants priorisé (`Component Order`)
Pour l'item cible sélectionné (ex. *Couperet Noir*, *Sablier de Zhonya*, *Écho de Luden*, *Lame d'infini*), Scio déplie récursivement la recette `ItemDB[target].from`, soustrait les composants **déjà présents dans ton inventaire**, puis classe les composants restants par **priorité d'achat** :

$$\text{CompScore}(c) = w_1 \cdot \text{SpikePassif}(c) + w_2 \cdot \text{StatFit}(c, \text{champ}, \text{phase}) + w_3 \cdot \text{ContextUrgency}(c, \text{Profile}) + w_4 \cdot \text{GoldEfficiency}(c)$$

Exemples concrets de ce que produit l'algorithme :
- **Mage sur *Compagnon de Luden*** : `1. Chapitre perdu` (spike mana + passif level-up) > `2. Alternateur Hextech` (burst de trade) > `3. Tome d'amplification`.
- **Bruiser sur *Couperet Noir*** :
  - Lane équilibrée / avantageuse → `1. Phage` (AD + vitesse de déplacement en trade) > `2. Pioche` > `3. Gemme exaltante`.
  - Lane difficile / besoin de survie ou CD → `1. Gemme exaltante` remonte devant `Pioche`.
- **ADC sur *Lame d'infini*** : `1. BF Glaive (1300g)` dès que l'or le permet (sinon `Pioche (875g)` > `Cape d'agilité (600g)`, car l'AD plat donne un bien meilleur DPS early que 15 % de crit isolé).
- **Mage sur *Zhonya* face à un Zed 5/0** : `1. Protège-bras du savant` (armure + stase) > `2. Baguette trop grosse`.
- **Bruiser sur *Maw* face à Syndra 6/1** : `1. Hexdrinker` (bouclier Lifeline + RM) > `2. Marteau de Caulfield`.

### 6.2 Solveur de « Panier Exact au Back » (Knapsack sur `currentGold`)
À chaque instant (et mis en évidence quand tu rappelles / meurs / es à la fontaine), Scio résout l'achat optimal avec :
- Ton **or exact en poche (`currentGold`)**.
- Tes **composants déjà possédés** (le coût de complétion est recalculé exactement).
- Ton **nombre de slots d'inventaire libres** (crucial en mid-game quand il ne reste que 1 ou 2 slots ! Si tu n'as plus qu'1 slot libre, Scio évite de te proposer 2 petits composants et privilégie le meilleur composant unique ou la complétion d'un épique).
- Une **règle d'achat de complétion** : si tu peux finir l'item complet (ou un composant épique à gros passif), c'est prioritaire sur un éparpillement de composants basiques.
- **Reliquat d'or** : si tu es en Faille et qu'il reste ≥ 75g et 1 slot libre (ou slot de balise), proposition discrète de **`+ Balise de contrôle (75g)`** ou **`+ Bottes (300g)`** si tu n'as pas encore tes bottes T1.

#### Exemple concret de sortie affichée dans l'overlay
> **Prochain item :** `Gueule de Malmortius` *(68 % AP • Syndra 6/1)*
> **Ordre composants :** `1. Hexdrinker` → `2. Marteau de Caulfield` → `Complétion`
> **Avec tes 1 420g :** **`Acheter : Hexdrinker (1 300g) + Balise de contrôle (75g)`** *(reste 45g)*

---

## 7. Couche IA Décisionnelle Rapide — Architecture Multi-Provider

Plutôt que d'enfermer Scio sur un seul fournisseur, la couche IA repose sur une interface unique (`DecisionAdvisor`) supportant **3 adaptateurs légers** au choix dans les paramètres (plus le mode `Off` 100 % local Rust).

### 7.1 Providers supportés & choix recommandé

| Provider | Latence cible | Coût / Free Tier | Cas d'usage idéal dans Scio |
| --- | --- | --- | --- |
| **Gemini Flash-Lite** *(Google AI Studio — Recommandé par défaut)* | ~200–450 ms | **Free Tier sans CB** *(sinon ~$0,10/1M in)* | Meilleur équilibre : `response_schema` JSON strict natif, excellente compréhension des synergies LoL / *ARAM: Mayhem*, mode sans *thinking* rapide, peut fournir une **micro-raison FR de 3–5 mots**. |
| **OpenAI-compatible** *(Groq / Cerebras / OpenRouter)* | **~100–250 ms** | **Free Tier sans CB** *(Groq ~1 000 req/j)* | Option gratuite la plus rapide (LPU Groq / Cerebras) ; un seul adaptateur générique (URL + modèle + clé) compatible avec l'ensemble de l'écosystème. |
| **Jev** *(TypeSafe AI — System One)* | **~70–350 ms** | Payant *(~$0,042/1M in, sortie gratuite)* | Probabilités mathématiques calibrées natives (`Choice` / `Score` / `Noul`) évaluées en parallèle sans génération de texte. |
| **Off (Local Rust uniquement)** | **< 1 ms** | **0 € / Offline** | Moteur déterministe seul (OP.GG + Lolalytics WR + BDD items + Threat Engine). |

### 7.2 Ce qu'on envoie au provider (`state` compact ancré sur notre BDD)
Chaque requête envoie un contexte minimaliste (~400–700 tokens en clés courtes) construit par Rust :
- `match` : mode (`CLASSIC` / `ARAM` / `MAYHEM`), `game_time_sec`, `team_gold_diff`, dragons/objectifs pris et à venir.
- `player` : champion, rôle, niveau, items actuels, `current_gold`, slots libres, augments déjà possédées (si Mayhem).
- `enemies` : pour les 5 ennemis → champion, niveau, KDA, `equipped_gold`, `threat_score`, items actuels (noms + tags clés).
- `candidate_items` : **Top 5 items complets pré-validés par Rust** avec leurs **vraies stats, coût restant, WR du slot (Lolalytics) et résumé du passif du patch actif** (issus de `item_db_<patch>`).
- `candidate_augments` *(si Mayhem)* : les **3 augments proposées** avec leur **description exacte du patch actif** + nombre de rerolls restants.

### 7.3 Sorties typées attendues (JSON strict ou questions parallèles Jev)

#### En Faille / ARAM classique (sur événement)
1. **`best_next_item`** : choix parmi les 5 items candidats pré-validés par Rust + score de confiance (0–100 %) + micro-raison optionnelle (≤ 5 mots, ex. *« Zed + Vi dive »*).
2. **`sitting_component`** : `"none" | "anti_heal_800g" | "hexdrinker" | "seekers" | "qss"`.
3. **`component_priority_override`** : choix parmi les composants épiques de l'item cible (ex. `phage` vs `kindlegem`, `hexdrinker` vs `caulfield`).
4. **`win_condition`** : `"teamfight_5v5" | "peel_carry" | "pick_catch" | "splitpush" | "play_for_objectives" | "scale_safe"`.
5. **`focus_priority`** : champion ennemi prioritaire à shutdown/neutraliser.

#### En ARAM: Mayhem (au tirage des 3 augments)
1. **`augment_decision`** : `"augment_1" | "augment_2" | "augment_3" | "reroll"` → tranche **quelle augment prendre ou s'il vaut mieux Reroll** (en sachant combien de rerolls il reste).
2. **`augment_scores`** : note individuelle (1–10) + micro-raison courte pour chacune des 3 augments en croisant ton champion, **tes augments déjà choisies**, ton build et la compo adverse.

### 7.4 Politique d'appel ultra-économe, rôle indicatif & fallback
**Règle d'or** : la couche IA doit consommer **le moins possible** et servir d'**information / second avis** (jamais de décision impérative qui écraserait silencieusement le moteur local ou casserait la cohérence du Core Build).

- **Budget strict par partie (mode Éco par défaut)** :
  - **Plafond configurable** (ex. **6 à 8 appels max par partie** en Faille, + **1 appel par tirage d'augments** en ARAM: Mayhem).
  - **Payload ultra-compact** (~400–700 tokens en entrée, ~60–100 tokens en sortie JSON strict) → **0 €/mois** sur le Free Tier Gemini Flash-Lite / Groq, ou < 0,0005 $/partie en payant.
  - **Aucun appel inutile en early game** : pas d'appel avant le choix des bottes / 2e item (sauf si un adversaire passe à ≥ 3 kills très tôt), car le Slot 1 suit le Core Build local.
- **Déclencheurs strictement ciblés** :
  - **À un vrai point de décision d'achat** : mort ou retour à la fontaine avec suffisamment d'or (`≥ 800g`) ET changement réel de l'état depuis le dernier appel (cooldown minimum de **2–3 minutes** entre deux appels automatiques).
  - **En ARAM: Mayhem** : uniquement quand tu saisis les 3 augments proposées pour évaluer le meilleur choix / `Reroll`.
  - **À la demande** : bouton discret « Avis IA » en mode interactif (`Alt+Shift+C`).
- **Déduplication** : hash d'état normalisé → zéro appel doublon si rien de majeur n'a changé.
- **Rôle purement indicatif dans l'UI** :
  - Le moteur déterministe Rust (ancré sur OP.GG + Lolalytics WR + BDD items) reste toujours la **recommandation de base affichée en < 1 ms**.
  - L'avis IA s'affiche comme un **badge informatif discret** à côté de l'item qu'il préfère (ex. `IA 74% • Zed+Vi`) + un micro-tag macro optionnel (`Peel carry` / `Play for Soul`) uniquement quand la confiance dépasse le seuil configuré (≥ 60 %). Si l'IA diverge du #1 Rust, elle ne l'écrase pas : elle signale l'alternative pour que **tu** gardes le dernier mot.
- **Timeout strict (1 500 ms) & Fallback 0 ms** : si offline, clé absente ou plafond d'appels atteint, fonctionnement 100 % local sans erreur visible.

### 7.5 Interface extensible côté Rust
```rust
#[async_trait]
pub trait DecisionAdvisor: Send + Sync {
    async fn advise_match(&self, ctx: &MatchDecisionContext) -> Result<MatchAdvice, AdvisorError>;
    async fn advise_augments(&self, ctx: &AugmentDecisionContext) -> Result<AugmentAdvice, AdvisorError>;
}
```
Implémentations prévues :
- `GeminiFlashLiteAdvisor` : client HTTP Google AI Studio (`response_schema` strict, `thinkingBudget: 0`).
- `OpenAiCompatibleAdvisor` : client HTTP générique compatible **Groq**, **Cerebras**, **OpenRouter**, **Mistral** (base URL + modèle + clé).
- `JevAdvisor` : client HTTP TypeSafe AI (`Choice` / `Score` parallèles à probabilités calibrées).
- `LocalHeuristicAdvisor` : fallback 100 % local utilisant uniquement le moteur Rust.
- `MockAdvisor` : réponses déterministes instantanées pour les tests automatisés et le dev sous Linux.

---

## 8. Résumé de ce qui distingue Scio des overlays existants

| Critère | Overlays classiques (Blitz, Porofessor, U.GG) | **Scio** |
| --- | --- | --- |
| **Build recommandé** | Build statique au plus haut winrate du patch | **Recalculé en temps réel** selon la vraie menace adverse (items réels, hybrides, lead, scaling) |
| **Composants & Back** | Non géré (tu te débrouilles au shop) | **Ordre des composants priorisé + panier exact pour ton `currentGold` et tes slots libres** |
| **Composants tampons** | Ignorés | **Anti-heal 800g / Hexdrinker / Seeker's / QSS** détectés au bon moment |
| **Gold Diff en jeu** | Absent ou approximatif | **Team Gold Diff exact (inventaires équipés)** + profil AD/AP pondéré par le lead |
| **ARAM: Mayhem** | Tier list générique hors contexte | **Notation des 3 augments + décision `Reroll` contextualisée** (tes augments + build + compo) |
| **Clarté en jeu** | Sur-chargé (KDA, KP, CS charts inutiles) | **Épuré au strict utile** : Gold Diff, Timers + Rappels, Achat exact, Summoners |
| **Empreinte perf** | Electron / Overwolf lourd (chutes de FPS) | **Tauri v2 + Rust + SolidJS**, 1 fenêtre overlay, zéro blur, zéro LLM local |
