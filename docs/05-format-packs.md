# BombTracker — 05. Format des packs

> Comment on écrit un pack : dossiers, fichiers YAML, images, règles de validation.
> S'appuie sur le modèle du domaine (04). Le public visé est un **joueur qui n'est pas développeur** (02 §1).
> Légende : **[A]** = décidé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.
> [P] Le guide des auteurs de packs, en anglais, est [`PACKS.md`](../PACKS.md) : il ne décrit que ce que le tracker lit déjà.

---

## 1. Principes [P]

1. **Lisible avant tout** : un fichier doit se comprendre sans documentation. Les formes courtes existent pour les cas fréquents, les formes longues pour le reste.
2. **Un fichier = un rôle**, déterminé par le dossier où il se trouve.
3. **Références par nom**, jamais par numéro ni par position dans une image.
4. **Aucune erreur silencieuse** : tout nom inconnu, toute clé mal écrite, toute image manquante bloque le chargement avec un message précis.
5. **Valeurs par défaut documentées** : ce qu'on n'écrit pas a une valeur connue et listée dans ce document.

### Conventions de nommage

| Quoi | Convention | Exemples |
| --- | --- | --- |
| **Clés** YAML (les mots du format) | `snake_case` anglais | `visible_if`, `hint_kinds` |
| **Identifiants** (ce que l'auteur nomme) | minuscules, chiffres, tirets | `hookshot`, `forest-medallion`, `kokiri-forest` |
| Noms affichés | texte libre, en anglais | `Forest Medallion` |
| Couleurs | hexadécimal | `"#1C2E31"` |

Les deux conventions se distinguent au premier coup d'œil : ce qui contient un `_` est un mot du format, ce qui contient un `-` est un nom choisi par l'auteur.

### Références

| Écriture | Signification |
| --- | --- |
| `hookshot` | l'item `hookshot` du jeu par défaut du fichier (déclaré par `game:`) |
| `mm/hookshot` | l'item `hookshot` du jeu `mm` |
| `compact` | le layout `compact` du même pack |
| `oot-keys/keys` | le layout `keys` du pack `oot-keys` |

---

## 2. Structure d'un pack [P]

```
oot-standard/
├── pack.yaml               # le manifeste
├── games/
│   └── oot/                # un dossier par jeu ; le nom du dossier est l'identifiant du jeu
│       ├── game.yaml       # nom, listes, zones, types de hints, settings
│       ├── items.yaml      # les items
│       ├── sheets.yaml     # planches de sprites (facultatif)
│       └── images/         # une image par item, et/ou des planches
├── layouts/                # un fichier par layout ; nom du fichier = identifiant
│   ├── compact.yaml
│   ├── keys.yaml
│   └── hints.yaml
├── themes/
│   └── dark.yaml
├── backgrounds/            # images de fond et leurs emplacements nommés (§6.6)
│   └── oot64.yaml
├── presets/                # compositions prêtes à l'emploi
│   └── keysanity.yaml
├── fonts/
└── images/                 # images de décor partagées par les layouts
```

- Tous les dossiers sont facultatifs : un pack peut ne contenir que des layouts (et dépendre d'un pack qui fournit le jeu).
- [A] **Packs officiels** : le pack `oot` fournit le jeu OoT et tous ses layouts (OoT64 pour le jeu hors stream, clés, hints, notes…) et ses presets. Le pack `oot-compact` ne contient que les layouts Compact pensés pour le stream (Compact, Compact FR/Franco, Compact RSL, Compact RoT…) et dépend de `oot` (`requires`). [A] Les deux sont **dans le store** (dépôt `BombTracker-packs`), pas dans l'application : on peut les modifier sans sortir une version du tracker. L'application installe `oot` depuis le store au premier lancement sans pack. *(Retour de RawZ06.)*

### Arbre de chargement [A]

Les fichiers ne sont pas découverts en parcourant les dossiers : ils sont lus **en suivant les références**, depuis `pack.yaml`.

```
pack.yaml
├── games: [oot]               → games/oot/game.yaml
│                                  └── files: [items, items-songs, sheets]
├── layouts: [compact, keys]   → layouts/compact.yaml
│                                  ├── theme: dark          → themes/dark.yaml
│                                  ├── background: oot64    → backgrounds/oot64.yaml
│                                  └── include: medallions  → layouts/medallions.yaml
└── presets: [keysanity]       → presets/keysanity.yaml
```

- On peut découper librement un jeu en plusieurs fichiers (`items-dungeons.yaml`, `items-songs.yaml`…), à condition de les lister dans `files:` de `game.yaml`.
- **Un fichier que personne ne référence n'est pas lu**, et le tracker affiche un avertissement (« `items-old.yaml` is not used »).
- Un identifiant défini deux fois est une erreur.

---

## 3. Le manifeste : `pack.yaml` [P]

```yaml
id: oot-standard
name: OoT Standard
version: 1.0.0          # version du pack (03 §7.2)
tracker: "0.1"          # version du tracker visée (03 §7.2)
authors: [RawZ]
description: Item tracker for OoTR standard races, with keys and hints.
requires:               # facultatif
  oot-items: ">= 2.0"

# Racines de l'arbre de chargement (§2)
games: [oot]
layouts: [compact, keys, hints]
presets: [keysanity]

illustration: illustration  # facultatif : une image de images/, par son nom
```

| Clé | Obligatoire | Défaut |
| --- | --- | --- |
| `id`, `name`, `version`, `tracker` | oui | |
| `authors`, `description` | non | vide |
| `requires` | non | aucune dépendance |

- [P] `requires` : chaque pack nécessaire et sa version minimale (`">= 0.2"`, ou `"0.2"`). Le pack nécessaire doit être installé, dans la **même majeure** et pas plus ancien (03 §7.2), sinon c'est une erreur. Ses jeux sont connus des layouts du pack, comme les siens. Thèmes, polices, fonds et fragments restent propres à chaque pack : un pack copie ceux dont il a besoin.
| `games`, `layouts`, `presets` | non | aucun |
| `illustration` | non | aucune |

Seuls les layouts listés ici sont proposés à l'utilisateur. Les fragments et les thèmes sont chargés parce qu'un layout les référence.

- [P] `illustration` : l'artwork du pack, affiché en fond de chacun de ses presets sur l'accueil (07 §3.1), dans l'esprit du PoC. C'est le nom d'une image du dossier `images/` du pack, comme les autres images de décor ; une image absente est une erreur. Format conseillé : 16:9 (par exemple 1280×720), le sujet à droite, car le nom du preset s'écrit en bas à gauche.

---

## 4. Un jeu

### 4.1 `game.yaml`

```yaml
name: Ocarina of Time

# Les autres fichiers du jeu (§2)
files: [items, sheets]

# Listes de valeurs réutilisables par les marques des items
lists:
  dungeons:
    - { id: unknown, label: "?" }
    - { id: deku,    label: DEKU }
    - { id: dodongo, label: DC }
    - { id: jabu,    label: JABU }
    - { id: forest,  label: FOR }
    - { id: fire,    label: FIR }
    - { id: water,   label: WAT }
    - { id: shadow,  label: SHA }
    - { id: spirit,  label: SPI }
    - { id: free,    label: FREE }
  checked:
    show: { at: up-right, shift: { right: 10, up: 11 } }   # [A] où se dessine la valeur (§4.3)
    values:
      - { id: no, label: "" }            # [P] label vide et pas d'image : rien ne s'affiche
      - { id: yes, image: check }        # [P] une image (par son nom) dessinée par-dessus l'item

# Les lieux du jeu, pour les hints
zones:
  kokiri-forest: Kokiri Forest
  lost-woods: Lost Woods
  deku-tree: Deku Tree
  # ...

# Les objectifs des hints « path »
goals:
  gohma: Queen Gohma
  volvagia: Volvagia
  gold-skulltula: Gold Skulltula Tokens
  # ...

# Les emplacements qui peuvent être hintés (liste finie)
locations:
  frogs-2: Frogs 2
  skull-mask: Deku Theater Skull Mask
  anju-chickens: Anju's Chickens
  # ...

# Les types de hints et les champs à saisir
hint_kinds:
  woth:      { name: Way of the Hero, fields: [zone] }
  barren:    { name: Barren,          fields: [zone] }
  path:      { name: Path,            fields: [zone, goal] }
  always:    { name: Always,          fields: [location, item] }
  sometimes: { name: Sometimes,       fields: [location, item] }
  dual:      { name: Dual,            fields: [location, item, location, item] }
  item:      { name: Item,            fields: [item, zone] }
  free:      { name: Note,            fields: [text] }

# Settings de la seed (Should)
settings:
  keysanity: { name: Keysanity, type: bool, default: false }
  mq-dungeons: { name: MQ dungeons, type: number, min: 0, max: 12, default: 0 }
```

[P] Une valeur de liste a un `label`, une `image`, les deux ou aucun. Le label s'affiche sous l'item dès qu'il n'est pas vide (`"????"` sur la première valeur s'affiche donc aussi) ; l'image se dessine par-dessus l'item, à sa taille. Sans `label`, une valeur affiche son id (`forest` s'écrit « forest »), sauf si elle a une `image` : elle n'écrit alors rien.

Champs de hint disponibles : `zone`, `goal`, `location`, `item`, `text`. Les `zone`, `goal` et `location` se choisissent dans les listes du jeu ; `item` dans les items du jeu ; `text` est libre.

Les trois familles de hints d'emplacement [A] :

| Famille | Fonctionnement |
| --- | --- |
| **Always** | L'emplacement est toujours hinté (Frogs 2, Skull Mask…) : il est **écrit en dur dans le layout**, l'utilisateur ne saisit que l'item. |
| **Sometimes** | L'utilisateur **choisit l'emplacement** dans la liste finie `locations`, puis l'item. |
| **Dual** | Comme Sometimes, mais avec **deux emplacements** (et leurs items) dans un même hint. |

Chaque hint garde en plus un **champ texte libre** facultatif : pour un emplacement absent de la liste, ou pour noter une précision.

### 4.2 `items.yaml`

Chaque item est une **progression** (`toggle` par défaut, `steps` ou `counter`) avec des **marques** facultatives (04 §3).

```yaml
items:
  # Toggle : la forme la plus courte
  fire-arrow: Fire Arrow
  dins-fire: Din's Fire

  # Toggle obtenu dès le départ
  kokiri-sword:
    name: Kokiri Sword
    default: true

  # Steps : une étape par entrée, dans l'ordre
  hookshot:
    name: Hookshot
    steps:
      - { name: Hookshot, image: hookshot }
      - { name: Longshot, image: longshot }

  # Steps qui ne changent que le texte affiché
  bomb-bag:
    name: Bomb Bag
    steps:
      - { text: "20" }
      - { text: "30" }
      - { text: "40" }

  # Counter
  gold-skulltula:
    name: Gold Skulltula Token
    counter: { max: 100 }

  # Toggle + marque qui parcourt la liste « dungeons »
  forest-medallion:
    name: Forest Medallion
    marks:
      dungeon: dungeons

  # Une marque placée autrement que sa liste, et le texte des étapes centré en bas (§4.3)
  wallet:
    name: Wallet
    text: { at: down }
    marks:
      seen: { list: checked, show: { at: up-left } }
    steps:
      - { text: "200" }
      - { text: "500" }
      - { text: "999" }

  # Counter dont le max dépend d'une marque (vanilla / MQ)
  forest-small-key:
    name: Forest Temple Small Key
    marks:
      mode: [vanilla, mq]
    counter:
      max: { vanilla: 5, mq: 6 }
```

| Clé d'un item | Défaut |
| --- | --- |
| `name` | obligatoire (la forme courte `id: Nom` le fournit) |
| `image` | une image du même nom que l'item (§5) |
| `steps` | aucune : sans `steps` ni `counter`, l'item est un `toggle` [A] |
| `default` | état de départ : `true` / `false` pour un toggle, un numéro d'étape ou une valeur pour `steps` et `counter`. Absent = `false`, étape 0, ou `min` |
| `counter.min` / `counter.step` | `0` / `1` |
| `counter.show_zero` | [A] `false` : à son minimum, le compteur est grisé et n'affiche pas de nombre (Triforce). `true` : il reste allumé et affiche `0` (Gold Skulltulas) |
| `marks` | aucune. Une marque s'écrit avec le nom d'une liste, ses valeurs, ou `{ list, show }` / `{ values, show }` |
| `text` | le placement du texte des étapes et du compteur (§4.3) ; absent = `{ at: down-right }` |
| `steps[].image` | l'image de l'item |
| `steps[].name` | le nom de l'item |

`steps` et `counter` ne peuvent pas être utilisés ensemble.

### 4.3 Placement des textes et des marques [A]

Un item porte sa présentation : le placement de son texte et de chacune de ses marques se déclare **une fois, dans le jeu**, et tout layout qui pose l'item en hérite, avec ou sans fond. Déclarer un médaillon dans un autre tracker suffit : son label est déjà au bon endroit.

```yaml
show: { at: down, shift: { down: 12 }, font_size: 13 }
```

- `at` : le point d'ancrage dans la case de l'item, parmi `center`, `up`, `down`, `left`, `right`, `up-left`, `up-right`, `down-left`, `down-right`. Le texte se colle au bord ou au coin nommé, à l'intérieur de la case ; `center` le centre.
- `shift` : un décalage à partir de l'ancrage, en pixels (de l'image du fond, ou unités logiques sans fond), avec `up`, `down`, `left`, `right`. Un label sous l'item s'écrit `at: down` décalé vers le bas.
- `font_size` : la taille du texte, à la place de celle du thème.
- Une valeur de marque avec `image` dessine l'image à la taille de l'item, déplacée de `shift`.

Où se déclare le placement, du plus général au plus précis [A] :

1. par défaut : le texte en `down-right`, les marques en `down`, sans décalage ; les polices et tailles viennent du thème (§7) ;
2. la liste (`lists.<nom>.show` dans game.yaml) : pour tous les items qui l'utilisent. Une liste avec `show` s'écrit `{ show, values }`, sans `show` elle reste une simple liste de valeurs ;
3. l'item : `text:` pour son texte, `{ list, show }` ou `{ values, show }` pour une marque ;
4. l'emplacement d'un fond (§6.6), **seulement en relatif** : un `shift` qui s'ajoute et un `font_size`, pour une case d'un cadre un peu décalée.

[A] Un item affiche **toutes ses marques en même temps**, chacune à son placement (par exemple le donjon sous le médaillon et « MQ » en haut à droite). Les actions `cycle_mark` font tourner la première marque.

Le layout ne contient jamais de pixels.

---

## 5. Images [A] [P]

Une image se désigne **par son nom**, sans extension. Le tracker la cherche dans cet ordre :

1. dans les **planches** déclarées par `sheets.yaml` ;
2. dans le dossier `images/` du jeu, puis dans le dossier `images/` du pack : `hookshot.png`, `hookshot.svg` ou `hookshot.webp`.

Un nom trouvé à deux endroits est une **erreur** (ambiguïté), pas un choix silencieux.

### Une image par item

Il suffit de déposer `images/hookshot.png` : l'item `hookshot` l'utilise sans rien écrire.

[A] **Une seule image par item pour tout le pack** : tous les layouts montrent la même image d'un item (ou de son étape). Un layout ne remplace pas l'image d'un item ; pour un autre dessin, on crée un autre item.

### Planches de sprites : `sheets.yaml`

Les cases sont **nommées**, ligne par ligne :

```yaml
sheets:
  items:
    file: images/items.png
    cell: 32x32
    names:
      - [deku-stick, deku-nut, bombs, bow, fire-arrow, dins-fire]
      - [slingshot, ocarina, bombchu, hookshot, longshot, ice-arrow]
      # "_" pour une case vide ("-" seul n'est pas accepté par YAML entre crochets)
      - [boomerang, lens, beans, hammer, _, light-arrow]
```

On peut mélanger : une planche pour les items de base, des fichiers séparés pour quelques items.

Formats acceptés : PNG, WebP, SVG. Polices : TTF, OTF, WOFF2.

---

## 6. Layouts

### 6.1 Structure d'un fichier

```yaml
name: Compact
game: oot               # jeu par défaut des références d'items
theme: dark             # facultatif, sinon le thème par défaut

content:
  - row: [deku-stick, deku-nut, bomb-bag, bow, fire-arrow, dins-fire]
  - row: [slingshot, ocarina, bombchu, hookshot, ice-arrow, farores-wind]
  - grid:
      columns: 6
      items:
        - forest-medallion
        - fire-medallion
        - water-medallion
        - spirit-medallion
        - shadow-medallion
        - light-medallion
```

### 6.2 Les nœuds

Chaque entrée de `content` est un nœud. Une **liste de noms** est la forme courte d'une liste d'items.

| Nœud | Forme courte | Forme longue (clés principales) |
| --- | --- | --- |
| `row` | `row: [a, b, c]` | `gap`, `align`, `content` |
| `column` | `column: [a, b, c]` | `gap`, `align`, `content` |
| `grid` | | `columns` (nombre), `gap`, `items` ou `content` |
| `item` | `- hookshot` | `item`, `style`, `size`, `show` (`image`, `text`, `mark`), `on` (actions) |
| `text` | `text: Songs` | `text`, `style` |
| `image` | `image: separator` | `image`, `size` |
| `hints` | `hints: [woth, barren]` | `kinds`, `max`, `style`, `width` [P] (300 par défaut) ; pour `always` : `locations` (les emplacements écrits en dur) |
| `note` | `note: notes` | identifiant de la note, `lines`, `width` [P] (240 par défaut) |
| `popup` | | `trigger` (l'item qui l'ouvre), `content` |
| `link` | | `text` ou `image`, `url` |
| `spacer` | `spacer: 8` | taille |
| `include` | `include: medallions` | un fragment (§6.4) |

`align` place les enfants en travers du conteneur : `start`, `center` ou `end`. Par défaut, centrés en hauteur dans une ligne, au début (à gauche) dans une colonne. **[P]**

Exemple de forme longue :

```yaml
content:
  - row:
      gap: 8
      align: center
      content:
        - item: hookshot
          size: 40
        - item: forest-medallion
          show: [image, mark]          # affiche la marque « donjon » sous l'image
        - item: bomb-bag
          on:
            left_click: retreat         # remplace les actions par défaut (04 §3.4)
            right_click: advance
```

Actions : `advance`, `retreat`, `cycle_mark`, `cycle_mark_back` (marque précédente), `scroll_forward` / `scroll_back` (la molette par défaut, 04 §3.4), `toggle_popup`, `nothing`.

Le nœud `hints` [P] :

- forme courte : `hints: [woth]`, une liste libre de 5 lignes ;
- forme longue : `kinds` (les types acceptés, le premier par défaut), `list` (le nom de la liste dans l'état, par défaut le premier type), `width` (la largeur en unités logiques, 300 par défaut : un layout garde sa taille, §6.5), `max` (nombre de lignes, 5 par défaut) ou `locations` (une ligne par emplacement écrit en dur, pour un type dont le premier champ est un emplacement) ;
- le layout doit avoir un `game:`.

Exemple de layout de hints :

```yaml
content:
  - hints:
      kinds: [always]
      locations: [frogs-2, skull-mask, biggoron-sword]   # en dur : on ne saisit que l'item
  - hints: { kinds: [sometimes, dual], max: 6 }          # emplacement choisi dans la liste
  - hints: { kinds: [woth], max: 5 }
  - hints: { kinds: [barren], max: 3 }
  - hints: [free]
```

### 6.3 Visibilité conditionnelle

Tout nœud accepte `visible_if`. Les conditions sont **structurées**, pas du texte à interpréter : elles se valident au chargement.

```yaml
visible_if: { setting: keysanity }                     # setting booléen vrai
visible_if: { item: hookshot }                         # item obtenu (progression > 0)
visible_if: { item: hookshot, at_least: 2 }            # Longshot
visible_if: { item: forest-small-key, mark: { mode: mq } }
visible_if: { not: { setting: keysanity } }
visible_if: { all: [ { item: bow }, { item: fire-arrow } ] }
visible_if: { any: [ { item: hookshot }, { item: mm/hookshot } ] }
```

### 6.4 Réutilisation : fragments et styles

- Un **fragment** est un fichier de `layouts/` qui commence par `fragment: true`. Il ne s'affiche pas seul ; on l'insère avec `include: medallions`. Il évite de recopier un bloc (les médaillons, la ligne des chansons) entre plusieurs layouts.
- Un **style** est un ensemble nommé de propriétés défini dans le thème (§7), appliqué avec `style: big`.
- [A] **On factorise, on ne paramètre pas.** Pas de composants à paramètres, pas de variables, pas de boucles. On préfère un peu de redondance à des paramètres : chaque bloc écrit en entier peut être ajusté finement, sans contrainte imposée par un modèle commun.

### 6.5 Taille [A]

- Les tailles s'expriment en **unités logiques** : 1 unité = 1 pixel à l'échelle 1.
- [A] Un layout s'affiche à sa **taille de définition** (sa taille naturelle, ou celle de son fond) : il ne s'agrandit pas avec la fenêtre. La fenêtre prend la taille du tracker (07 §5).
- [A] Le seul agrandissement est le **zoom** choisi par le joueur (x1, x1.5, x2, 07 §3.3) : il multiplie toutes les tailles, le rendu reste identique.
- [P] Plus de clé `resize` ni de `columns: auto` : sans fenêtre qui change de taille, le `reflow` n'a plus d'usage. `resize:` dans un layout est une erreur qui dit de l'enlever.
- Les images SVG restent nettes à toutes les échelles. Les images bitmap peuvent demander un rendu `pixelated` (thème) pour le pixel art.

### 6.6 Fonds et emplacements [A]

Tout layout peut avoir une **image de fond**. Le fond est décrit à part, dans `backgrounds/<id>.yaml`, avec ses **emplacements nommés** : les pixels décrivent l'image (comme `cell:` dans `sheets.yaml`), le layout ne parle que de noms. On peut ainsi reprendre n'importe quel fond dessiné, même si ses cases ne sont pas régulières.

```yaml
# backgrounds/oot64.yaml
image: oot64-background          # une image, par son nom (§5)
size: 335x433                    # la taille de l'image : c'est la taille du layout
slots:
  deku-stick:     { x: 28,  y: 28,  size: 35 }                 # un carré
  deku-nut:       { x: 69,  y: 28,  size: 35 }
  zeldas-lullaby: { x: 279, y: 23,  size: 30 }
  notes:          { x: 10,  y: 380, width: 200, height: 40 }   # un rectangle
```

```yaml
# layouts/oot64.yaml
name: OoT 64
game: oot
background: oot64
place:
  - deku-stick                                      # forme courte : l'item va dans l'emplacement du même nom
  - { slot: bottle-1, item: bottle }                # un item dans un autre emplacement
  - { slot: go-mode, item: go-mode, style: go-mode }
  - slot: notes                                     # n'importe quel nœud peut aller dans un emplacement
    content:
      - note: notes
```

- `x`, `y` : le coin haut gauche de l'emplacement dans l'image, en pixels de l'image ; `size` pour un carré, `width` et `height` pour un rectangle.
- [A] Ajustements relatifs d'une case (§4.3) : `text: { shift, font_size }` pour le texte de l'item posé là, `marks: { <marque>: { shift, font_size } }` pour une marque. Le `shift` s'ajoute à celui de l'item ; l'ancrage ne change pas.

```yaml
  wallet: { x: 193, y: 236, size: 35, text: { shift: { up: 3 }, font_size: 16 } }
  forest-medallion: { x: 28, y: 365, size: 35, marks: { dungeon: { shift: { down: 1 } } } }
```
- [P] Les images de décor (le fond, le `glow` d'un style) se cherchent par leur nom dans le dossier `images/` du pack.
- [A] **Nom par défaut** : un élément de `place:` sans `slot:` va dans l'emplacement qui porte le nom de son item, comme les images (§5).
- [P] **Fragments d'emplacements** : un fragment peut avoir `place:` au lieu de `content:`. `- include: equipement` dans `place:` ajoute ses entrées, qui vont dans les emplacements du fond du layout qui l'inclut. Plusieurs fonds qui nomment leurs emplacements pareil (les variantes « Compact ») partagent ainsi leurs listes ; seules les positions changent, dans chaque `backgrounds/<id>.yaml`. Un fragment `place:` inclus dans `content:` (ou l'inverse) est une erreur.
- [A] **Un emplacement par ligne**, pas de raccourci pour déclarer une rangée : c'est explicite et ça accepte les espacements irréguliers. Un raccourci pourra venir plus tard si c'est pénible.
- Un layout a soit `place:` (les éléments vont dans les emplacements), soit `content:` (rangées et grilles, dessinées par-dessus l'image en partant du coin haut gauche). Les deux ensemble sont une erreur.
- [P] Dans un emplacement, l'image de l'item **remplit** l'emplacement (le plus petit côté pour un rectangle, en haut à gauche) ; son texte et ses marques se placent par rapport à l'item (§4.3). Un autre nœud (note, hints, colonne…) prend la taille de l'emplacement.
- [P] Un layout avec un fond a la **taille de l'image**, ou celle de son rognage (`crop`, ci-dessous).
- [A] **Rognage** : un fond peut déclarer `crop`, la partie de l'image qui s'affiche. Il sert à enlever un bord (le cadre du haut d'OoT64) pour coller un autre layout contre celui-ci sans bord entre les deux.

```yaml
# backgrounds/oot64.yaml
image: oot64-background
size: 335x433
crop: { top: 12 }                # [P] pixels retirés de chaque côté : top, bottom, left, right (0 par défaut)
```

- [P] Les emplacements gardent leurs coordonnées **dans l'image entière** : rogner ne les déplace pas, on n'a rien à recalculer. La taille du layout devient celle de l'image rognée.
- [P] Erreurs : rognage plus grand que l'image, emplacement qui tombe (même en partie) dans la partie rognée.
- Erreurs : fond, image ou emplacement inconnu (avec suggestion), deux éléments dans le même emplacement, emplacement qui sort de l'image. Avertissement : emplacement laissé vide.

---

## 7. Thèmes : `themes/<id>.yaml` [P]

```yaml
background: "#1C2E31"
font: { file: fonts/outfit-bold.ttf, size: 11, color: "#FFFFFF" }

item:
  size: 32
  gap: 4
  missing: { opacity: 0.5, grayscale: true }   # item pas obtenu
  max_color: "#00FF00"                          # compteur ou étapes au maximum
  text: { file: fonts/visitor1.ttf, size: 18 }  # [P] police du compteur et du texte des étapes (sinon `font`)
  mark: { file: fonts/visitor1.ttf, size: 14 } # [P] police des labels de marque (sinon `font` en `mark_color`)
  rendering: smooth                             # ou pixelated

styles:
  big:     { size: 48 }
  title:   { font: { size: 14 }, color: "#FFD200" }
  counter: { font: { file: fonts/visitor1.ttf, size: 18 } }   # [P] une police par style
  go-mode: { glow: glow }                                     # [P] une image (par son nom) dessinée derrière l'item obtenu
```

Un layout sans thème utilise le thème par défaut du tracker. Un style peut redéfinir n'importe quelle propriété du thème pour un nœud.

[P] Le `glow` se dessine à la taille de son image, centré sur l'item, par-dessus les items voisins mais sous l'item lui-même, et tourne lentement (un tour en 8 s), comme dans LinSoTracker.

[P] Une police que le navigateur refuse de lire n'empêche pas l'affichage : le texte prend la police système et une erreur apparaît dans la console. (`cmd.ttf` du modèle OoT 64 est dans ce cas : le pack officiel utilise `visitor1.ttf` pour les labels.)

---

## 8. Presets : `presets/<id>.yaml` [P]

Une composition prête à l'emploi (04 §7). La disposition réutilise le vocabulaire des layouts (`row`, `column`), sans proportions : chaque layout garde sa taille (§6.5).

```yaml
name: Keysanity
layouts: [compact, keys, hints]

arrangement:
  row:
    - compact
    - column: [keys, hints]       # l'un sous l'autre, à droite du compact

settings:
  oot/keysanity: true
```

- `arrangement` suffit : `layouts:` n'est utile que sans `arrangement`, pour mettre des layouts côte à côte.
- [A] Pas de pourcentage : la taille d'une zone découle de ses layouts. Un pourcentage est une erreur qui dit de l'enlever.
- Un nom simple désigne un layout du même pack, `pack/layout` celui d'un autre pack.
- Un preset s'enregistre aussi depuis l'app (barre d'outils → *Presets* → *Save as preset…*) : le fichier produit a ce format.

Preset OoTxMM, avec deux jeux et une fusion d'items :

```yaml
name: OoTxMM shared items
layouts: [oot-standard/compact, mm-standard/compact]
arrangement:
  row: [oot-standard/compact, mm-standard/compact]
links:
  - [oot/hookshot, mm/hookshot]
  - [oot/bow, mm/bow]
```

---

## 9. Validation [P]

Le pack est entièrement vérifié **au chargement**, et par la CI du store avant publication. Chaque message donne **le fichier, la ligne, la colonne et une suggestion** quand c'est possible.

```
error: unknown item "hookshoot"
  --> layouts/compact.yaml:4:38
   |
 4 |   - row: [slingshot, ocarina, bombchu, hookshoot]
   |                                        ^^^^^^^^^ did you mean "hookshot"?
```

### Erreurs (le pack ne se charge pas)

- Fichier YAML mal formé.
- **Clé inconnue** (`colums`, `visibleif`) : avec suggestion de la clé proche.
- Clé obligatoire absente, valeur du mauvais type, nombre hors limites.
- Identifiant invalide (majuscules, espaces) ou défini deux fois.
- Référence vers un item, une liste, une zone, un layout, un style ou un setting inconnu.
- Image introuvable ou ambiguë ; police introuvable.
- `steps` et `counter` ensemble.
- `include` qui forme une boucle.
- Version du tracker incompatible (03 §7.2), dépendance manquante ou de mauvaise version.

### Avertissements (le pack se charge)

- Fichier YAML présent dans le pack mais référencé par personne (§2) : il n'est pas lu.
- Image ou police jamais utilisée.
- Item défini mais présent dans aucun layout du pack.

### Schéma pour l'éditeur

Le dépôt fournit un **schéma JSON** par type de fichier dans [`schemas/`](../schemas) (`pack`, `game`, `game-file`, `layout`, `theme`). La commande `tracker schema <dossier>` les écrit où on veut. Une ligne en tête de fichier active l'autocomplétion, la documentation au survol et le soulignement des erreurs dans VS Code (extension YAML de Red Hat) :

```yaml
# yaml-language-server: $schema=../../../schemas/layout.schema.json
```

Les schémas sont écrits à la main (le lecteur de packs est écrit à la main lui aussi, pour garder les positions) ; un test vérifie que tous les fichiers du pack `oot` (sa copie figée dans `crates/wasm/tests/fixtures`) les respectent.

### En ligne de commande

```
tracker validate <dossier du pack>
```

Affiche chaque erreur et avertissement avec la ligne concernée, et échoue s'il y a une erreur. La CI du store valide ainsi chaque pack.

---

## 10. Questions ouvertes

1. ~~Conventions de nommage~~ : validées (§1).
2. ~~État de départ~~ : clé `default` (§4.2).
3. ~~Fichiers d'un jeu~~ : arbre de chargement depuis `pack.yaml`, avertissement pour un fichier non référencé (§2).
4. ~~Composants paramétrés~~ : non, ni paramètres ni boucles ; fragments et styles uniquement (§6.4).
5. ~~Emplacements des hints~~ : always en dur, sometimes et dual dans une liste finie, texte libre en complément (§4.1).
6. ~~Type de progression implicite~~ : un item sans `steps` ni `counter` est un toggle, sans rien écrire (§4.2).
