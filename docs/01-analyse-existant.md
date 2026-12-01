# RawZTracker — 01. Analyse de l'existant

> Étape 1 du cahier des charges : s'imprégner de l'ancien tracker (RawZLinsoTracker Rust v0.7.0) et de l'écosystème OoTR,
> pour poser les bases du nouveau tracker.
> L'ancien code reste disponible sur GitHub : `Rawz06-Studio/RawZLinsoTrackerRust` (branche `main`, tout était poussé au moment de la suppression locale).

---

## 1. Le contexte : OoT Randomizer

- **OoTR** ([ootrandomizer.com](https://ootrandomizer.com/)) mélange les emplacements des objets d'Ocarina of Time. La logique garantit qu'une seed est finissable sans glitch. Version stable actuelle : v9.1 (dev v9.1.x).
- Réglages qui ont un impact sur le tracking : clés et boss keys (keysanity), skulltulas (tokensanity), scrubs, cows, pots, crates, beehives, haricots magiques, chansons, entrées (donjons, boss, overworld, spawns), donjons Master Quest, notes d'ocarina, gossip stones et hints, triforce hunt, conditions du pont et de Ganon, prix des boutiques, inventaire de départ, ice traps.
- Les trackers se rangent en trois familles, souvent séparées (wiki [Trackers](https://wiki.ootrandomizer.com/index.php?title=Trackers)) :
  - **Item trackers** : ce qui a été trouvé.
  - **Map trackers** : quels checks sont accessibles (vert/orange/rouge…).
  - **Entrance trackers** : quelle entrée mène où (ER).
- **Règle de course** (racetime.gg, SRL) : l'autotracking et les trackers avec logique sont **interdits** en course standard. Un tracker « race-legal » doit pouvoir fonctionner sans aucune logique.

### Panorama des trackers existants

| Tracker | Type | Points notables |
| --- | --- | --- |
| **LinSoTracker** (LinSoraK) | Item + map, desktop (Python/pygame) | Templates JSON personnalisables, très utilisé en restream FR. C'est la base de notre ancien tracker. |
| **EmoTracker** (packs Hamsda, coavins…) | Item + map + entrées | Framework générique à packs (JSON + Lua), map multicolore (vert/orange/bleu « peekable »/jaune « tricks »), autotracking (coavins). Packs souvent plus maintenus. |
| **Track-OoT** | Map web | Logique vert/jaune/rouge, sanity settings, WotH/Barren, notes, **mode réseau multi-joueurs**, import du spoiler log. |
| **Hashfrog Tracker** | Item + hints web | Layouts générés depuis un preset, **éditeur UI**, import/export JSON, presets tournoi. |
| **Gossip Stones / GSTHD** | Item + hints desktop | Drag & drop des hints et chansons, layouts personnalisables. |
| **Tracker of Time / Fenhl / Barinade** | Desktop | Autotracking émulateur (BizHawk, Project64, RetroArch), Archipelago, trackers en réseau (Fenhl). |
| **HoodTracker** | Items + checks + entrées | Utilise directement la logique du randomizer. |
| **TOoTR ER, Lobsterzelda, Rattrack, brakkum** | Entrées | Paires d'entrées, chemins les plus courts, dessin de liens entre régions. |

### Ce qu'on retient de l'écosystème

- **Le layout est un sujet récurrent** : JSON à la main (Hashfrog, LinSo), drag & drop (GSTHD), packs images (EmoTracker). Personne n'a un format agréable à écrire.
- **Fragmentation** : items, map et entrées sont rarement dans le même outil.
- **Maintenance inégale** : beaucoup de packs « not updated », support MQ ou v9 incomplet.
- **Hints mal outillés** : souvent une simple zone de notes.
- **Sync rare** : seuls Track-OoT et Fenhl ont du multi-utilisateur. C'est un vrai atout de notre ancien tracker (rooms restream).
- **Import du spoiler log / des settings** : c'est ce qui évite la configuration manuelle (Track-OoT, Hashfrog).

---

## 2. L'ancien tracker : RawZLinsoTracker Rust

### 2.1 Vision d'ensemble

**PoC** de réécriture en **Rust + egui** des deux trackers de production : le tracker en ligne (VueJS) et le tracker hors ligne LinSoTracker 2.4 (Python). Une seule base de code pour :

- un **client desktop** (Windows `.exe`, Linux `.AppImage`, macOS `.dmg`, menu système natif) ;
- un **client web** (WASM via trunk) ;
- un **serveur** (axum) : rooms WebSocket partagées, API de monitoring, hébergement du client web, image Docker ;
- une CI GitHub qui bumpe la version, tague, publie les releases et déploie la préprod à chaque push sur `main`.

| Crate | Rôle | Taille indicative |
| --- | --- | --- |
| `core` | Modèles des fichiers tracker, comportement des items, moteur LinSo (items, maps, règles, logique), protocole de sync | ~3 400 lignes (dont `linso/engine.rs` 1 570) |
| `server` | Hub de rooms, WebSocket, API REST, fichiers statiques | ~450 lignes + tests de sync |
| `client` | UI egui : menu d'accueil, rendu des trackers, rendu LinSo fidèle à pygame, sons, sauvegardes, réseau, dossier de templates utilisateur | ~5 000 lignes |

### 2.2 Deux familles de trackers, deux moteurs

C'est le premier problème structurel : **deux formats proches mais différents, lus par deux codes différents**.

| | `restream/` | `linso/` |
| --- | --- | --- |
| Origine | Ancien tracker web (Vue) | Templates LinSoTracker 2.4 (`.template` = zip) |
| Exemples | compact, compactfr, compactrsl, compactrot, compacttp, archives (pot, tot, oot64, mm64, tp) | oot64, oot3D, keysanity, majorasmask64/3D, alttp, OoTxMM, twilightprincess(+map), Tutorial |
| Fonctions | Items simples, compteurs, labels, checks, go mode | Tout ça + évolutions, sous-menus, hints, items conditionnels, drag & drop, **maps avec logique et règles** |
| En ligne | **Oui** (rooms partagées) | Non, local uniquement |
| Code | `core/model.rs` + `core/logic.rs` | `core/linso/*` + `client/local/*` |

### 2.3 Le format JSON (ce qu'on veut quitter)

Un `tracker.json` est un **tableau positionnel** : `[informations, datas, fonts, items, maps?]`. Extrait typique :

```json
{
  "Id": 9,
  "Kind": "EvolutionItem",
  "Name": "Hookshot",
  "Positions": { "x": 250, "y": 40 },
  "SheetInformation": { "row": 1, "column": 11, "SpriteSheet": "Normal" },
  "isActive": false,
  "Hint": null,
  "OpacityDisable": 0.5,
  "NextItems": [ ... ]
}
```

Défauts constatés :

- **Coordonnées absolues partout** (`Positions`, `DrawBoxRect`, `ButtonRect`, flèches…) : aucun alignement, aucune grille, aucun flux. Déplacer une ligne d'items = modifier N coordonnées à la main.
- **Verbosité et duplication** : chaque police répète `Name/Size/Colors{Normal,Max}` en RGB décomposé ; chaque `ListBox` répète fond, rectangles et flèches à l'identique. Des fichiers de 2 000 à 4 700 lignes.
- **Structure implicite** : sections repérées par leur position dans le tableau, IDs numériques à maintenir à la main, BOM dans certains fichiers.
- **Nommage incohérent** : `PascalCase`, `camelCase` et noms ambigus mélangés (`valueMax` / `maxValue` / `maxValueAlternate`, `Positions` au pluriel pour un point, `OpacityDisable`…).
- **Sprites par (ligne, colonne)** dans une planche : illisible, fragile si la planche change.
- **Logique en chaînes Python** évaluées (`"do('CanAccessForest') and have('Forest Keys', '>=2')"`), sans typage ni validation au chargement. Un nom d'item mal écrit = check silencieusement faux.
- **Pas de réutilisation** : `compact`, `compactfr`, `compactrsl`, `compactrot` sont des copies quasi identiques ; pas d'héritage, de composants ni de variables.
- **Layout figé** : taille fixe en pixels (`Dimensions`), aucune adaptation à la fenêtre ; le zoom est global.

### 2.4 Catalogue des comportements d'items (à conserver)

Comptage sur tous les templates du dépôt :

| Kind (ancien nom) | Occurrences | Comportement |
| --- | --- | --- |
| `Item` | 631 | On/off. |
| `CheckItem` | 331 | Item + coche secondaire (ex. donjon fini, médaillon trouvé). |
| `EvolutionItem` | 262 | Progression d'étapes (Hookshot → Longshot, Strength 1/2/3). |
| `LabelItem` | 181 | Item + étiquette cyclique (ex. donjon associé à un médaillon : FOR, FIR, WAT…). |
| `AlternateCountItem` | 159 | Compteur avec maximum alternatif (ex. clés vanilla / MQ). |
| `IncrementalItem` | 74 | Paliers de valeur affichés (sacs : 30/40/50). |
| `AlternateEvolutionItem` | 46 | Évolution avec labels alternatifs. |
| `SubMenuItem` | 23 | Ouvre un sous-panneau d'items. |
| `GoModeItem` | 14 | Indicateur « Go mode » avec glow. |
| `CountItem` | 12 | Compteur min/max/pas (skulltulas, pièces de triforce). |
| `OpenLinkItem` | 3 | Ouvre une URL. |
| `DraggableEvolutionItem` | 1 | Item qu'on fait glisser sur un autre ou sur un check de map. |
| `EditableBox` | 1 | Zone de texte libre. |

Plus des mécanismes transverses : `Hint` et `HintItems` (affichés au clic molette), `ActiveItems`/`InactiveItems` (enfants visibles selon l'état du parent), `AlwaysEnable`, opacité désactivée, glow de fond, polices personnalisées, couleur « Max » quand un compteur est plein.

**Observation clé** : ces 13 « kinds » sont en réalité des combinaisons de quelques primitives (état booléen, index d'étape, compteur borné, label cyclique, enfants conditionnels, lien). Le nouveau modèle gagnerait à exposer ces primitives et à composer, plutôt qu'à multiplier les types.

### 2.5 Maps, logique et règles (templates « map »)

- Une map = image de fond + liste de checks positionnés : `SimpleCheck` (un point) ou `Block` (groupe de sous-checks, avec zone).
- Chaque check porte une condition. Des **conditions nommées** (`ActionsConditions`) se composent : `do('CanUseExplosive')`.
- Fonctions disponibles : `have(item, '>=2')`, `do(condition)`, `rules(option)`, check déjà fait, etc. L'ancien code a réécrit un **mini-parseur d'expressions** (`and/or/not`, appels) pour remplacer l'`eval` Python.
- **Règles / options** (`RulesOptions`) : cases cochables groupées en listes (« Main Rules », « Random Spawn ») qui masquent des checks ou déclenchent des actions sur des items. C'est l'ancêtre d'un système de **settings de seed**.
- Compteur de checks accessibles / restants, drag & drop d'items sur les checks, sous-menus paginés avec flèches.

### 2.6 Synchronisation en ligne (point fort à garder)

- Protocole JSON sur WebSocket : `join(room, name)`, `set(item, value)`, `reset` ; le serveur répond `snapshot`, `update` (avec `rev` et `origin`), `reset`, `error`.
- Client **optimiste** : le changement local s'affiche tout de suite ; les messages concernant un item sont retenus tant que le serveur n'a pas renvoyé tous les échos de ce client.
- Seuls les items modifiés circulent : chaque client déduit les valeurs par défaut de son propre fichier.
- Rooms insensibles à la casse, limites (nombre de rooms, items par room), expiration des rooms inactives, API pour lister/supprimer les rooms.
- Limite : uniquement pour la famille `restream`, et les valeurs sont typées par kind (`Flag`, `Number`, `Check`, `Label`, `Count`) : changer de modèle d'item casse le protocole.

### 2.7 Atmosphère visuelle

- Trackers **compacts pensés pour le restream** (ex. `compact` : 385×270 px), fond sombre bleu-vert (`#1C2E31` / `#335156`), sprites 35×35 issus des planches OoT64, polices pixel (`visitor1.ttf`, `upheavtt.ttf`) et Outfit pour les labels.
- Items non obtenus en transparence (opacité 0,5) et/ou grisés, chiffres verts quand le max est atteint, labels courts en surimpression (« 30 », « 40 », noms de donjons).
- Menu d'accueil illustré (artworks Link, Sheik…) avec badges « officiel », « mise à jour », « incompatible ».
- Sons de sélection/annulation, raccourcis (Ctrl+Shift+R reset, Ctrl+Shift+L go live, Échap options, Ctrl+L mini-fenêtre web).

### 2.8 Ce qui a coûté cher

- **Fidélité pixel à pygame** : une bonne partie du client (`local/view.rs`) reproduit le recadrage des surfaces et le contour de texte de `ptext`. C'est du travail de compatibilité, pas de produit.
- **Deux moteurs parallèles** pour deux formats qui disent presque la même chose.
- **Données typées par l'ancien format** jusque dans le protocole réseau et les sauvegardes.
- Gros fichiers monolithiques (`engine.rs`, `local/mod.rs` > 1 300 lignes).

---

## 3. Enseignements pour le nouveau tracker

### À garder

1. Une base unique **desktop + web**, avec un serveur léger et des releases automatiques.
2. Les **rooms partagées** avec mise à jour optimiste et révisions.
3. Le **catalogue de comportements** d'items (§2.4) et le système maps + conditions nommées + options.
4. L'esprit **compact / restream** : petit, lisible, beau sur un overlay OBS.
5. Le dossier de **templates utilisateur** et les sauvegardes locales.
6. Des **tests** qui chargent tous les packs du dépôt.

### À changer

1. **Un seul format, un seul moteur.** Pas de « famille restream » contre « famille LinSo ».
2. **Un langage de layout déclaratif** à la place du JSON : lignes, colonnes, grilles, espacements, alignements, composants réutilisables, variables et thèmes. Les coordonnées absolues deviennent l'exception.
3. **Séparer les trois couches** : *données du jeu* (items, checks, régions), *logique* (conditions typées, validées au chargement), *présentation* (layout et style). Un même jeu doit pouvoir avoir plusieurs layouts (compact restream, full, map) sans recopier les données.
4. **Références par nom** (et non par ID ou par ligne/colonne de planche), avec des erreurs claires au chargement : nom inconnu, sprite manquant, condition invalide, avec fichier et ligne.
5. **Modèle d'état générique** (primitives composables), indépendant du format, pour que la sync et les sauvegardes ne cassent pas quand on ajoute un type d'item.
6. **Rechargement à chaud** du layout pendant qu'on l'écrit.
7. **Mode race-legal** explicite : logique et aides désactivables d'un coup.

### Pistes ouvertes par l'écosystème

- Entrance tracking intégré (paires, warps, spawns).
- Hints structurés (WotH, Barren, Path, emplacements), pas seulement du texte libre.
- Import des settings ou du spoiler log OoTR pour préconfigurer un tracker.
- Autotracking émulateur, plus tard et désactivable (interdit en course).
- Multi-jeux : OoT, MM, OoTxMM, ALttP, TP sont déjà dans les templates.

---

## 4. Questions pour l'étape 2 (cahier des charges)

1. **Cibles** : desktop + web comme avant ? Overlay OBS (source navigateur) prioritaire ?
2. **Techno** : rester en Rust/egui, ou passer à une UI web (le layout déclaratif ressemble beaucoup à du CSS flex/grid) ?
3. **Langage de layout** : DSL maison, KDL, YAML/TOML, ou du code (Lua, TypeScript) ? Éditeur visuel en plus ?
4. **Compatibilité** : faut-il importer les anciens templates LinSo / restream, ou repartir proprement ?
5. **Périmètre v1** : item tracker seul, ou items + map + logique dès le départ ? Entrées et hints ?
6. **Logique** : écrire nos propres conditions, ou réutiliser la logique officielle d'OoTR (fichiers JSON de régions du randomizer) ?
7. **Sync** : mêmes rooms qu'avant ? Rôles (joueur, commentateur, lecture seule) ? Plusieurs joueurs dans une même room (restream à 2-4 coureurs) ?
8. **Jeux** : OoTR seul en v1, ou moteur générique dès le départ ?
