# Scio — Design « Encre & Signal »

Ce document est la source unique des règles visuelles et ergonomiques de Scio. Il couvre la fenêtre principale et l'overlay.

- Toute modification d'interface le suit.
- Tout changement de jeton, de composant ou de règle le met à jour dans le même commit.

| Quoi | Où |
| --- | --- |
| Jetons : thème daisyUI `scio-dark`, `@theme` Tailwind, classes `scio-*` | `src/styles/app.css` |
| Icônes SVG | `src/shared/Icon.tsx` |
| Coque : rail, barre du haut, toasts | `src/shell/` |
| Polices et licences | `src/assets/fonts/<famille>/` |

## 1. Intention

On regarde Scio entre deux actions : pendant la sélection des champions, au retour à la fontaine, après la partie. L'identité « Encre & Signal » sert ce coup d'œil.

- **Encre** : des noirs profonds et un blanc pur. L'interface se tait.
- **Signal** : un seul vert-lime, pour ce que Scio recommande ou adapte.
- **Images du jeu** : les splash arts, portraits, objets, runes et sorts portent la reconnaissance. La typographie les accompagne et ne les remplace jamais.

## 2. Principes

| # | Principe | Ce qu'il impose |
| --- | --- | --- |
| 1 | Coup d'œil sans défilement | Champ Select et En jeu tiennent sans défiler dans 1120×740, la taille par défaut. Ils restent lisibles au minimum, 900×620. Réglages, Historique et Pool peuvent défiler. |
| 2 | Une action principale par écran | Un seul bouton signal par écran. Les autres actions sont secondaires ou discrètes. |
| 3 | Scio explique ses choix | Chaque recommandation porte une ligne « pourquoi » marquée du signal. Un bloc sans contenu disparaît ou affiche une phrase utile. |
| 4 | Toasts pour confirmer, bannières pour bloquer | Un import ou une sauvegarde donne un toast. Une bannière n'annonce qu'un blocage durable (§8). |
| 5 | Ne jamais arracher l'utilisateur | La page Partie suit la phase du jeu. Sur une autre page, un toast propose « Ouvrir ». |
| 6 | La couleur double une forme | Chaque couleur de sens va avec un signe, un mot ou une icône : `+`/`−`, « AP », coche, anneau. |
| 7 | Images d'abord | Splash arts, portraits, bans, objets, runes, sorts et augments restent des images, avec repli sur initiales (`GameIcon`). |

## 3. Couleurs

### Jetons

| Rôle | Classe | Valeur | Usage |
| --- | --- | --- | --- |
| Fond (ink-0) | `bg-base-100` | `#0a0b0d` | fenêtre, rail, barre du haut |
| Carte (ink-1) | `.scio-panel`, `bg-panel` | `#111317` | cartes, segments, bannières, barre d'action |
| Contrôle (ink-2) | `bg-base-200` | `#171a1f` | pills, touches, entrée active du rail, toasts |
| Actif (ink-3) | `bg-base-300` | `#1f232a` | élément sélectionné, interrupteur, case vide |
| Trait | `border-line` | blanc 7 % | bord des cartes, séparateurs de zones |
| Cadre | `border-frame`, `ring-frame` | blanc 12 % | bord des contrôles, anneau des images |
| Texte 1 | `text-base-content` | `#ffffff` | titres, valeurs, texte principal |
| Texte 2 | `text-base-content/70` | blanc 70 % | texte secondaire |
| Texte 3 | `text-muted` | `#838a96` | libellés, métadonnées ; plancher de contraste |
| Signal | `text-signal`, `bg-signal` + `text-signal-ink` | `#cbf15b` / `#0b0d06` | action principale, marqueur « pourquoi » |

### Sens dans le jeu

| Sens | Classe | Valeur | Forme associée |
| --- | --- | --- | --- |
| Allié, dégâts AP, IA | `info`, `secondary` | `#4d9bff` | côté gauche, « AP », « IA » |
| Ennemi, danger, perte, vente | `error` | `#ff5867` | côté droit, `−`, anneau rouge |
| Avantage, gain, achat conseillé | `success` | `#4fd69c` | `+`, coche, anneau vert |
| Attention, échantillon faible, dégâts AD, relance | `warning` | `#ffb547` | « AD », libellé explicite |
| Or, coûts, ultime R | `gold` | `#e9b949` | chiffres en or, ligne R |
| Rareté prismatique des augments | `ring-fuchsia-300/80` | — | seule teinte hors palette, car c'est le code couleur du jeu |

### Règles du signal

- Le fond signal est réservé au bouton principal de l'écran et à de petits badges d'adaptation, comme « +W ».
- Ailleurs, le signal est un trait, un point ou un texte court : la barre « pourquoi », un marqueur d'adaptation.
- Toujours en aplat franc.
- L'interrupteur Overlay activé reste en encre (ink-3, bouton blanc), car un état n'est pas une recommandation.

### Garde-fous

- Les fonds restent dans l'échelle ink-0 → ink-3, et le texte principal reste blanc pur.
- Toute nouvelle teinte entre d'abord dans ce document, avec son rôle.
- La profondeur vient des valeurs d'encre et des traits. Interdits : flou, `backdrop-filter` (bloqué par `pnpm lint:policy`), halo, ombre portée, dégradé décoratif. Seule exception : le voile de lisibilité des splash arts (§7).
- Hors palette : violet, lavande, néon, crème et blancs cassés. Ce sont les marqueurs génériques que la refonte écarte.

## 4. Typographie

### Familles

| Famille | Classe | Rôle |
| --- | --- | --- |
| Sporting Grotesque 400 et 700 (Velvetyne, OFL) | `font-display` | marque, noms de champion, grands chiffres, libellés `.scio-label` de la fenêtre principale |
| Host Grotesk variable 300–800 (OFL) | `font-sans`, par défaut | texte, boutons, chiffres denses, libellés de l'overlay |

- Sporting n'a pas d'esperluette. Son `unicode-range` exclut donc `&`, qui s'affiche en Host Grotesk.
- Les fichiers officiels restent non modifiés, avec leur licence, car l'OFL réserve les noms de police aux fichiers d'origine.

### Échelle de la fenêtre principale

| Usage | Taille | Famille et graisse | Interlettrage | Interligne |
| --- | --- | --- | --- | --- |
| Nom de champion sur le héros | 56 px au plus, réduit selon la longueur | Sporting 700 | −0,05 em | 1,25 |
| Grand chiffre (victoire du matchup) | 48 px | Sporting 700 | −0,04 em | 1 |
| Marque « s » | 34 px | Sporting 700 | −0,05 em | 1 |
| Texte courant | 14 px | Host 400–500 | 0 | 1,4 |
| Boutons, segments, texte dense | 13 px | Host 600 | 0 | 1,4 |
| Métadonnées, pills | 12 px | Host 500–600 | 0 | 1,4 |
| Libellé `.scio-label` | 11 px, capitales | Sporting 400 | +0,08 em | 1,4 |
| Entrée du rail | 11 px | Host 600 | 0 | 1,2 |

Dans l'overlay, le texte fait 10 à 12 px en Host Grotesk. Les libellés `.scio-label` y font 10 px, en Host Grotesk 600 et en capitales (§10).

### Chiffres et formats

- `tabular-nums` sur tout chiffre qui change ou s'aligne : or, timers, pourcentages, scores, compteurs.
- Format français :
  - virgule décimale : `51,5` ;
  - espace fine insécable U+202F avant `%` et entre les milliers : `51,5 %`, `8 912`, comme le donne `toLocaleString("fr-FR")` ;
  - signe moins U+2212 : `−1,2k`.
- Casse de phrase partout. Les capitales viennent uniquement de `.scio-label`.

## 5. Formes et espacement

| Élément | Rayon |
| --- | --- |
| Carte `.scio-panel` de la fenêtre principale | 14 px |
| Carte et widget de l'overlay | 10 px |
| Entrée du rail | 12 px |
| Bouton, champ, bouton-icône, toast | 10 px |
| Vignette, image d'objet ou de rune en carte | 8 px |
| Pill, segment, interrupteur | 999 px |
| `GameIcon` carré | 3 px |

- Traits de 1 px :
  - `border-line` autour des cartes et entre les zones ;
  - `border-frame` autour des contrôles ;
  - `ring-1 ring-frame` autour des images.
- Aucune ombre portée (`--depth: 0`), sauf une ombre de texte sous un nom posé sur un splash art.
- Grille de 4 px :
  - contenu de page : 14 px en haut et en bas, 28 px à gauche, 20 px à droite ;
  - 14 px entre deux cartes, 16 px dans une carte.
- Hauteurs :
  - bouton 36 px, ou 30 px pour un petit bouton ;
  - pill et onglet de segment 28 px ;
  - bouton-icône 34 px ;
  - touche 20 px.

## 6. Icônes

Jeu maison dans `src/shared/Icon.tsx`, utilisé par `<Icon name="…" size={…} />` :

- grille de 24, trait `currentColor` de 1,8, ou 2,2 à 12 px ;
- extrémités et jointures arrondies, sans remplissage (classe `.scio-icon`).

| Taille | Usage |
| --- | --- |
| 20 px | rail |
| 18 px | par défaut |
| 14 px | boutons, barre du haut, toasts |
| 12 px | pills |

| Nom | Sens |
| --- | --- |
| `live` | Partie, partie en cours |
| `explore` | Explorer |
| `history` | Historique |
| `pool` | Pool |
| `overlay` | Overlay |
| `settings` | Réglages |
| `pointer` | mode interactif de l'overlay |
| `move` | disposer les widgets |
| `download` | importer, mise à jour |
| `check` | succès |
| `alert` | attention, erreur |
| `close` | fermer |
| `chevronDown` | ouvrir un menu (bouton principal scindé), pill de sélection |
| `chevronRight` | séparateur d'une chaîne d'objets ou de compétences |
| `swap` | échanger Saut éclair entre D et F |
| `note` | note de matchup |
| `reroll` | relance d'augment (overlay Mayhem) |

- Une nouvelle icône suit la même grille et s'ajoute à ce tableau.
- Pas de glyphe texte pour une icône (`↻`, `✓`) : `<Icon>` à la taille du texte, dans un `inline-flex`.
- Un bouton sans texte porte un `aria-label` et un `title`, avec le raccourci clavier s'il existe.
- Les nouveaux composants prennent des icônes SVG. Le chevron `›` reste un séparateur typographique.

## 7. Images du jeu

- Portraits, objets, runes, sorts et augments passent par `GameIcon` : taille en pixels, repli sur initiales si l'image manque.
- Les bans et les joueurs morts passent en `grayscale` avec une opacité réduite.
- La couleur de l'anneau porte le sens :

  | Anneau | Sens |
  | --- | --- |
  | `ring-frame` | neutre |
  | `ring-success` | à acheter |
  | `ring-error` | à vendre |
  | `ring-gold` | back |
  | `ring-warning` | composant tampon |

- Sur un splash art :
  - un masque en dégradé fond l'image vers le centre ;
  - un voile ink-1, de 55 % sur les bords à 20 % au centre, garde le texte lisible.
- Sur la page En partie :
  - le splash de mon champion remplit sa colonne, sous un voile ink-0 vertical (35 % en haut, 94 % aux deux tiers, plein en bas) ;
  - les adversaires sont des arts de chargement (`championLoadingUrl`), sous un voile ink-0 qui part de 30 % de la hauteur ;
  - hors carries, l'art passe en gris à 85 % et à 50 % d'opacité.

## 8. Composants

### Classes de base (`src/styles/app.css`)

| Classe | Rôle |
| --- | --- |
| `.scio-panel` | carte : ink-1, trait, rayon `--radius-box` ; `bg-panel` pour le seul fond |
| `.scio-label` | libellé en petites capitales, `text-muted` |
| `.scio-kbd` | touche de raccourci, bord bas de 2 px |
| `.scio-surface` | fond des widgets de l'overlay : ink-0 à 80 %, cadre |
| `.scio-cooldown` | voile conique des temps de recharge |
| `.scio-icon` | trait des icônes SVG |
| `.scio-toast` | entrée d'un toast : 160 ms, opacité et 8 px de montée |
| `.scio-overlay` | racine d'`OverlayView` : passe ses `.scio-label` en Host Grotesk (§10) |

### Boutons

| Niveau | Rendu | Quand |
| --- | --- | --- |
| Principal | fond signal, texte signal-ink, 13 px semi-gras | l'action de l'écran, comme « Tout importer » ; une seule par écran |
| Secondaire | ink-3, cadre, texte 1 | action d'une carte : importer une page, actualiser |
| Discret | transparent, cadre, texte 2 | annuler, fermer, action rare |
| Icône | carré de 34 px, ink-1, trait, texte 2 ; actif en ink-3, cadre, texte 1 | contrôle compact, avec `aria-label` |

### Tuile

- `tileClass(highlighted)` dans `src/champ-select/tile.ts` : rayon 10 px, ink-0 et trait, 12 px de marge horizontale et 8 px de marge verticale.
- Mise en avant (champion de ton pool, champion actuel) : ink-3 et cadre, doublée d'un libellé `.scio-label` (« Ton pool », « Actuel »).
- Seul style des listes de champions et des statistiques de l'onglet Draft et de l'onglet « Banc ARAM ». Portrait rond de 38 px, nom en 14 px semi-gras, métadonnées en 11 px texte 3 séparées par « · », pourcentage à droite.

### Pills et segments

- **Pill** : 28 px, ink-2, trait, texte 2, 12 px semi-gras. Active : ink-3, cadre, texte 1.
- **Segment** : composant unique `src/shared/SegmentedControl.tsx` (`role="tablist"`) pour tout choix exclusif : onglets d'une page dans la barre du haut, rôles du pool, Faille/ARAM des stats perso et du Disposer, pages de build.
  - Les pills de 28 px (13 px semi-gras) sont regroupées dans un conteneur ink-1 tracé, avec 3 px de marge interne.
  - L'onglet actif passe en ink-3 avec un liseré intérieur cadre.
  - Icône de 16 px facultative à gauche (rôle). Compteur facultatif en texte 3, en chiffres tabulaires. Le `title` porte l'indication (« WR · joué »).
  - Pages de build : segment « nom · WR », affiché seulement s'il existe plus d'une page.

### Interrupteur et touches

- **Interrupteur** : 30×18, ink-3 et cadre. Activé : bouton blanc à droite.
- **Touche** : `.scio-kbd` à côté de chaque action qui a un raccourci.

### Barre « À importer »

- Composant `src/shell/ImportBar.tsx`, 62 px, ink-1, trait en haut, entre le contenu et la barre de débogage. Elle n'existe que sur la page Partie en Champ Select, quand un build est chargé.
- Gauche : le libellé `.scio-label` (masqué sous 1024 px, comme les noms des sorts), puis les trois éléments à importer, chacun précédé d'un ✓ (icône `check`, success) quand il est déjà importé :
  - les runes : keystone rond de 30 px, son nom, « Domination · Sorcellerie » ;
  - le set d'objets : icône et nom de la page ;
  - les sorts : deux icônes et `<kbd>D</kbd>` `<kbd>F</kbd>` avec leur nom.
- Droite : bouton principal scindé « Tout importer » (`src/shell/ImportButton.tsx`).
  - Partie principale : fond signal, icône `download`, enchaîne runes, set d'objets, sorts.
  - Chevron : ouvre au-dessus du bouton un menu « Importer les runes / le set d'objets / les sorts » et la mention « Import uniquement sur ton clic, conforme aux règles Riot ». Échap ou un clic à côté le ferme.
- Les cartes n'ont plus de bouton d'import.
- La coche ✓ occupe toujours sa place de 14 px : un import ne décale rien.

### Héros du Champ Select

- Carte 14 px : splash de mon champion à gauche et du vis-à-vis à droite (masque en dégradé), noms en `font-display` qui rétrécissent selon la longueur, pill de rôle (un vrai `<select>`) et « Vis-à-vis » + pill « Changer ».
- Centre : « Victoire du matchup » avec le nombre de parties et le rang si le matchup est connu, sinon « Victoire de <champion> ». Aucune jauge inventée.
- Dessous, la bande des équipes : alliés de 30 px (le joueur cerclé de blanc), bans de 22 px en gris à 40 %, ennemis cliquables (le vis-à-vis cerclé en error, `aria-pressed`). En ARAM : alliés et banc compact (victoire en pastille de 10 px sous chaque portrait), sans vis-à-vis ni rôle. La colonne droite du héros affiche « Équilibrage ARAM » : six valeurs (Infligés, Subis, Soins, Boucliers, Hâte, Hâte invoc.) en success, error ou neutre. Le détail du banc (dégâts infligés et subis, ce qu'apporte chaque champion) vit dans l'onglet « Banc ARAM » : le survol ne porte jamais seul une information.

### Onglets du Champ Select

- `src/champ-select/tabs.ts` décide des onglets selon le mode. Faille : « Build & runes » et « Draft » (compteur : counters). ARAM : « Build & runes » et « Banc ARAM » (compteur : banc). Mayhem : ajoute « Augments ».
- **Build & runes** : carte Build et carte Runes côte à côte, même hauteur, sans défilement à 1120×740.
  - Build : rangées Départ, Cœur, Ensuite, Situation, Priorité (étiquettes de 104 px). Le cœur garde ses noms sur deux lignes. « Priorité » montre l'ordre des sorts puis « Niv. 1–3 » en trois touches de 22 px.
  - Avec plusieurs pages de build, une ligne « pourquoi » (`WhyLine`) résume la page : style, deux atouts, une limite.
  - Pills de runes : keystone et icône de 14 px du style secondaire, pour distinguer deux pages au même keystone.
- **Draft** : une carte « Besoins de ton équipe » (pills, puis bans suggérés sous un trait), puis une carte « Meilleurs picks contre <vis-à-vis> » : ton pool en tête, puis « Counters méta » sans doublon du pool. Pool vide : « Configurer ton pool » ouvre la page Pool.

### Arbre de runes

- `src/champ-select/RuneTrees.tsx` : l'arbre complet des deux styles de la page. Keystones de 40 px, lignes de 28 px, secondaire de 25 px, fragments de 18 px.
- Sélection en couleur avec un anneau, le reste en gris à 22 %.
- Sous l'arbre, une ligne « pourquoi » (marqueur signal). Le pied de carte, collé en bas, montre l'aperçu de la note (une ligne, texte 1) ou « Note sur <vis-à-vis> », et « Ton bilan xV – yD » s'il existe.
- Un clic sur le pied ouvre l'éditeur (280 caractères) dans un popover ink-2 cadré au-dessus du pied : les runes restent visibles. L'aperçu suit la saisie.

### Page En partie

- La page occupe toute la zone de contenu (marges négatives de `main`) : colonne champion de 330 px (250 px sous `lg`), puis un volet droit qui défile seul.
- **Colonne champion** (`ChampionColumn`) : splash, « Niv. N · Rôle » en `scio-label`, nom en `font-display` de 56 px au plus, qui rétrécit selon la longueur. En bas, la page de runes compacte :
  - keystone de 52 px (40 px sous `lg`), nom en `font-display`, effet en texte 2 ;
  - trois runes principales, un trait, puis deux secondaires ; chaque case a une icône de 30 px, le nom (12 px, semi-gras) puis l'effet (texte 2), masqué sous `lg` pour garder la page compacte. Un effet inconnu n'est pas affiché (`runeEffect`).
- **Bande adverse** (`EnemyBand`) : les deux plus grosses menaces d'abord (« Carry 1 », « Carry 2 » en badge blanc), en couleur, avec jusqu'à deux counters de 32 px. Les autres sont plus étroits, en gris, avec un counter de 26 px. Sous le nom (dès `lg`) : le premier tag, suivi de l'or équipé pour les carries seulement. La sous-ligne et la rangée de counters gardent une hauteur fixe, pour que les noms restent alignés d'une tuile à l'autre. Dessous : Armure, Résist. magique, Soins en barres blanches sur ink-3, avec un mot (Faible, Moyenne, Élevée).
- **Ton build** (`BuildList`) : la page active du haut vers le bas. Les items possédés sont des lignes compactes à 45 %, cochées. Les autres ont une icône de 40 px, l'or cumulé restant en or et « ≈ N min » au rythme actuel. L'item cible porte un anneau signal ; un clic change la cible.
  - Si la recommandation diffère du prochain item de la page, une ligne l'explique sous l'item : « Au lieu de X : raison » avec l'icône de X barrée d'un signe interdit (error) quand elle le remplace, « Avant X : raison » quand elle remonte un item déjà prévu.
- **Compétences** (`SkillsBlock`) : Q W E R en `font-display`, cinq traits par sort (trois pour R), pleins en blanc. Dessous, les sept prochaines montées calculées sur les rangs réels : la première en case blanche, R en or.
- **Face à X** (`LaneOpponent`) : sous les compétences, seulement sur la Faille quand le vis-à-vis est connu. Il ne reprend rien de l'overlay ni du Tab (pas d'écart d'or, pas de sorts d'invocateur) :
  - sa rune clé (icône de 28 px, nom, effet) et son arbre secondaire (22 px), retrouvés par leur nom ;
  - deux chiffres en `font-display` de 20 px : le taux de victoire méta du duel, puis ton bilan perso « V – D ». Un chiffre absent n'est pas affiché ;
  - ta note de matchup, éditable toute la partie : texte 2 sans cadre, fond panel au focus, enregistrée à la sortie du champ. Elle remplace la bannière d'ouverture de la page.
- **Mayhem** : un segment « Partie » | « Augments ». Augments montre le widget des offres puis le classement, sans défilement imbriqué.

### Toasts

- **Position** : en haut à droite du contenu (14 px du haut, 20 px de la droite), trois au plus, le plus récent en bas. Ils ne couvrent jamais la barre « À importer » ni les actions du bas.
- **Rendu** : carte ink-2 avec cadre et rayon de 10 px. Elle contient une icône de 14 px, un texte de 13 px, une action éventuelle (« Ouvrir ») et un bouton fermer.

| Ton | Icône et couleur | Durée | Rôle ARIA |
| --- | --- | --- | --- |
| Succès | `check`, success | 4 s | `status` |
| Navigation | `live`, texte 1 | 8 s | `status` |
| Erreur | `alert`, error | jusqu'à fermeture | `alert` |

- Un toast au même texte relance la durée de celui déjà affiché, sans le recréer : un curseur qu'on fait glisser ne fait pas clignoter « Réglage enregistré ».
- API : `pushToast(tone, text, action?)` dans `src/shell/toasts.tsx`.

### Bannières

- **Position** : en tête du contenu, avec un liseré gauche de 3 px à la couleur du ton, une icône, un texte et une action éventuelle.
- **Usages** : uniquement les blocages durables :
  - raccourci global indisponible (warning) ;
  - base mémoire en erreur (error) ;
  - mise à jour prête à installer (info).

### États vides

- Une phrase dit quoi faire, par exemple « Lance une partie : ton matchup, tes runes et ton build apparaîtront ici dès la sélection. »
- Un bloc sans données ne s'affiche pas.

### Écrans longs

- **En partie** : la grille remplit la zone (`grid-rows-[minmax(0,1fr)]`). La colonne champion reste fixe ; le volet droit défile seul (`min-h-0`, `overflow-y-auto`). Aucun tableau des scores : il est déjà dans le jeu (Tab) et l'overlay.
- **Disposer** : le canevas garde le rapport 16:9 de l'écran de jeu et se met à l'échelle de la largeur disponible (`ScaledStage`, 1280×720). Les coordonnées enregistrées restent des pourcentages ; la fenêtre d'overlay ne change pas.
- **Réglages** : sections en `.scio-panel`, deux colonnes. Les réglages valables pour toute l'application ne vivent plus sur la page Overlay.
- **Boutons dans une carte** : secondaires (`btn-neutral`, trait `frame`). Le bouton principal plein est réservé à l'action unique de l'écran.
- **Coches** : icônes SVG `check` et `close`, pas de glyphes texte.

### Paliers de score

| Score | Rendu |
| --- | --- |
| ≥ 8 | success |
| ≥ 7 | info |
| autre | neutre : ink-3, texte 2 |

Le chiffre reste toujours affiché.

## 9. Coque de la fenêtre principale

```text
┌────────┬────────────────────────────────────────────────┐
│  rail  │ barre du haut                            56 px │
│  72 px ├────────────────────────────────────────────────┤
│        │ contenu, défile à l'intérieur              1fr │
│        ├────────────────────────────────────────────────┤
│        │ barre d'action (écrans qui importent)    62 px │
└────────┴────────────────────────────────────────────────┘
```

- **Rail** (72 px, ink-0, trait à droite), de haut en bas :
  - la marque « s » ;
  - les entrées de 58×56 px : icône de 20 px et libellé de 11 px. L'entrée active passe en ink-2 avec un liseré intérieur trait, en texte 1 et avec `aria-current="page"` ;
  - Réglages, poussé en bas ;
  - l'état du client : point de 6 px et « Client », ou « Mock » en développement ;
  - la version.
- **Barre du haut** (56 px, trait en bas), de gauche à droite :
  - le titre de la page en `.scio-label` texte 1 ;
  - le sous-titre en 13 px texte 3 (mode · patch) ;
  - les onglets de la page en segment ;
  - à droite, les contrôles de l'overlay : interrupteur « Overlay » avec sa touche, puis les boutons-icônes Interactif et Disposer. Disposer ouvre la page Overlay, sauf en partie sur la page Partie, où l'overlay en jeu se dispose sur place.
- **Contenu** : il défile à l'intérieur de sa zone, et les bannières s'affichent en tête. La grille de la coque porte `grid-rows-1` : sans cette ligne bornée à la fenêtre, une page longue fait défiler toute la fenêtre et pousse Réglages hors du rail.
- **Barres de défilement** : 6 px, rail transparent, pouce en trait, cadre au survol de la zone, texte 3 au survol du pouce. Jamais dans la fenêtre d'overlay.
- **Barre d'action** (62 px, ink-1) : seulement sur un écran qui importe. Elle contient le libellé « À importer », ce qui sera importé, et le bouton principal.

| Page | Icône | Contenu |
| --- | --- | --- |
| Partie | `live` | suit la phase : attente et dernier débrief en Veille ou Client, puis Champ Select, puis En partie |
| Explorer | `explore` | explorateur de builds hors partie |
| Historique | `history` | liste des dernières parties (27 rem) avec les stats perso dessous, débrief de la partie choisie à droite ; état vide quand rien n'est enregistré |
| Pool | `pool` | champion pool par rôle, import de l'historique |
| Overlay | `overlay` | aperçu (hors partie) ou canevas 16:9 mis à l'échelle (mode Disposer), guide, réglages des widgets |
| Réglages | `settings` | deux colonnes de sections : Général, IA, Raccourcis, Données (tranche, source, patch, sources méta), Mises à jour ; interrupteurs daisyUI ; la source « mock » n'existe qu'en développement ; un raccourci en double reste en brouillon et affiche une erreur |

Navigation :

- Scio s'ouvre sur Partie.
- **Raccourcis** : `Ctrl+1` à `Ctrl+6` ouvrent les pages du rail dans l'ordre (Partie, Explorer, Historique, Pool, Overlay, Réglages). Rangée de chiffres ou pavé numérique, lus par `event.code`, donc valables en AZERTY.
  - Locaux à la fenêtre principale, jamais globaux. Sans Alt, Maj ni Méta, ils ne croisent pas les raccourcis globaux (F8, Alt+Shift+E, Alt+Shift+C).
  - Ignorés quand le focus est dans un champ, une liste ou une zone éditable.
  - Affichés dans le `title` (« Partie · Ctrl+1 ») et dans `aria-keyshortcuts` de chaque entrée du rail.
- Un changement de phase met Partie à jour sur place. Sur une autre page, un toast de navigation propose « Ouvrir ». Le toast « Débrief prêt » ouvre Historique, qui montre toujours le débrief, même si une nouvelle sélection a déjà commencé.
- La page affichée ne change que sur un clic de l'utilisateur.

### Icône de l'application

- La marque « s » : Sporting Grotesque 700 en blanc pur, environ 55 % de la hauteur, centrée sur un carré ink-0 plein. Sans halo, dégradé ni signal.
- Source de 1024 px : `app-icon.png` à la racine. `pnpm tauri icon app-icon.png` régénère `src-tauri/icons/`.
- Le tray reprend l'icône de la fenêtre (`default_window_icon`).

## 10. Overlay

- **Disposition figée** : positions, tailles, contenu et ordre des widgets restent ceux d'avant la refonte. Seules la couleur et la typographie suivent ce document.
- **Fenêtre** : une seule fenêtre transparente. Les widgets reposent sur `.scio-surface`.
- **Libellés** : Host Grotesk 600 en 10 px (`.scio-overlay .scio-label`, donc aussi dans l'aperçu de la fenêtre principale). Les colonnes de libellés sont fixes (`w-11`, soit 44 px), et « TAMPON » mesure 61 px en Sporting Grotesque.
- **Largeur** : le widget Objets mesure `w-56`, soit 224 px. Une ligne ajoutée se mesure en mode interactif (Alt+Shift+C par défaut), où tous les widgets sont dépliés.

## 11. Accessibilité et mouvement

- **Contraste** : au moins 4,5:1 pour tout texte. `text-muted` est le plancher, vérifié de ink-0 à ink-3.
- **Focus** : focus clavier visible sur tout contrôle, avec un anneau blanc de 2 px décalé de 2 px.
- **Cibles** : au moins 28 px dans la fenêtre principale.
- **ARIA** :
  - `aria-label` sur tout contrôle sans texte ;
  - `aria-current="page"` sur la page active ;
  - rôles `status` et `alert` pour les toasts.
- **Mouvement** : transitions de 120 à 160 ms, uniquement sur la couleur, l'opacité et un léger déplacement. Aucune quand `prefers-reduced-motion: reduce`.

## 12. Vérifier un changement d'interface

1. **Avant.** Avec la skill `verify-scio`, capturer chaque écran touché, dans les scénarios concernés : Veille, 1. Champ Select, 2. Faille, 3. ARAM, 4. Mayhem. Si l'overlay est touché, le capturer aussi en mode interactif. Étape finie quand chaque écran touché a sa capture « avant ».
2. **Changement.** Modifier l'interface en suivant ce document.
3. **Après.** Refaire les mêmes captures, ouvrir chaque PNG et le comparer à son « avant ». Étape finie quand chaque paire est vue, sans débordement ni chevauchement à 1120×740.
4. **Gates.** Lancer `pnpm check`, puis `pnpm smoke:tauri` (voir `AGENTS.md`). Étape finie quand les deux sortent en code 0.
5. **Document.** Si un jeton, un composant ou une règle a changé, mettre ce document à jour dans le même commit.

## 13. Feuille de route

| Phase | Contenu | État |
| --- | --- | --- |
| 1. Fondations | palette Encre, polices Maillot, libellés | faite le 2026-12-02 |
| 2. Structure | rail, barre du haut, page Partie, toasts, icônes, marque | faite le 2026-12-02 |
| 3. Écrans | Champ Select, En partie compact, Disposer 16:9, Réglages en sections, Historique | faite le 2026-12-02 |
| 4. Confort | icône de l'application, raccourcis de navigation, finitions | faite le 2026-12-03 |

### Écarts à résorber

Aucun écart ouvert.
