# BombTracker — 04. Modèle du domaine

> Ce que le tracker manipule, indépendamment du YAML, de l'écran et du réseau (couche 1 de la Clean Architecture, voir 03 §2.3).
> Le format YAML (05) et l'architecture technique (06) découleront de ce modèle.
> Légende : **[A]** = décidé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.

---

## 1. Vue d'ensemble

```
Pack ──contient──▶ Game ──définit──▶ Item, Zone, HintKind, Setting
  │
  └──contient──▶ Layout ──référence──▶ Item (par identifiant)

Composition ──assemble──▶ Layouts + disposition + liens entre items + settings

TrackerState ──tient──▶ l'état de chaque Item + les Hints saisis
  ▲
  └── modifié uniquement par des Commands (base de l'annulation et de la synchro)
```

Trois idées structurent le modèle :

1. **Les données du jeu sont séparées de la présentation.** Un `Game` décrit les items ; un `Layout` les place. Un même item peut apparaître dans plusieurs layouts : c'est le même objet (02, B-C6).
2. **Un seul modèle d'état pour tous les items.** Au lieu de 13 types d'items, quelques primitives combinables. Le protocole de synchro et les sauvegardes ne connaissent que cet état générique : ajouter un comportement ne les casse pas (leçon du PoC, 01 §2.6).
3. **Tout changement passe par une commande.** Cela donne l'annulation, la synchro et les tests gratuitement.

---

## 2. Pack et Game

### Pack [P]

L'unité distribuée (dossier local ou store).

| Champ | Exemple | Rôle |
| --- | --- | --- |
| `id` | `oot-standard` | Identifiant unique dans le store. |
| `name` | `OoT Standard` | Nom affiché. |
| `version` | `2.1.0` | Version du pack (03 §7.2). |
| `tracker` | `0.6` | Version du tracker visée (03 §7.2). |
| `authors` | `[RawZ06]` | |
| `requires` | `oot-items >= 2.0` | Dépendances vers d'autres packs. |
| contenu | games, layouts, thèmes, images | |

Un pack peut ne contenir qu'un jeu (`oot-items`), que des layouts (`oot-compact-fr`), ou les deux.

### Game [P]

Décrit un jeu : `id` court (`oot`, `mm`), nom, et les listes suivantes.

- **Items** (§3).
- **Zones** : les lieux nommés du jeu (`kokiri-forest`, `deku-tree`…), utilisés par les hints et les labels de donjon.
- **Types de hints** (§5).
- **Settings** de seed (§7).

Tous les identifiants d'un jeu sont **préfixés par le jeu** : `oot/hookshot`, `mm/hookshot`. Deux jeux ne partagent jamais un identifiant (02, B-C5).

---

## 3. Item : une progression + des marques [P]

### 3.1 Le principe

Chaque item a :

- une **progression** principale, qui dit « combien » on l'a ;
- zéro, une ou plusieurs **marques**, des informations annexes qui tournent sur une liste de valeurs.

| Progression | État | Exemples |
| --- | --- | --- |
| `toggle` | 0 ou 1 | Fire Arrow, Din's Fire, Go mode |
| `steps` | 0 à N (0 = pas obtenu) ; chaque étape a son nom, son image et/ou son texte | Hookshot → Longshot ; Bomb Bag 20 / 30 / 40 ; Strength 1 / 2 / 3 |
| `counter` | entier entre `min` et `max`, avec un `step` | Gold Skulltulas (0-100), pièces de Triforce, petites clés |

| Marque | Valeurs | Exemples |
| --- | --- | --- |
| liste de valeurs cyclique | la première est « rien » | Donjon d'un médaillon (`?`, `deku`, `dodongo`, `jabu`, `forest`…), coche « terminé », « MQ / vanilla » |

[A] **Deux objets réunis dans une case** (la Lentille de vérité et l'Amour de Nayru, les boucliers Mojo et Hylien, dans les trackers « Compact ») sont un **item distinct** du jeu, en `steps` (`lens-and-nayru` : Lentille → Nayru → les deux), à côté des items séparés. Un layout utilise l'un ou l'autre ; dans une même room, l'item réuni et les items séparés ne se synchronisent pas.

### 3.2 Correspondance avec les anciens types (pour vérifier la couverture)

L'ancien format n'influence pas la conception (02, B-F10). Ce tableau sert seulement à vérifier qu'aucun besoin réel n'est perdu.

| Ancien type | Nouveau modèle |
| --- | --- |
| Item | `toggle` |
| EvolutionItem, IncrementalItem | `steps` |
| CountItem | `counter` |
| CheckItem | `toggle` + marque `done` |
| LabelItem | `toggle` + marque de donjon |
| AlternateEvolutionItem | `steps` + marque |
| AlternateCountItem | `counter` dont le `max` dépend d'une marque (`vanilla: 5`, `mq: 6`) |
| GoModeItem | `toggle` + style « glow » dans le layout |
| SubMenuItem, OpenLinkItem, EditableBox | Pas des items : éléments de layout (§6) |
| ActiveItems / InactiveItems | Visibilité conditionnelle dans le layout (§6) |
| DraggableEvolutionItem | Interaction de layout (drag & drop, Should) |

### 3.3 L'état d'un item

```
ItemState {
    progress: u32        // 0 = pas obtenu
    marks:    Vec<u32>   // index dans la liste de valeurs de chaque marque
}
```

C'est le seul format d'état. Il est le même pour tous les items, en mémoire, dans les sauvegardes et sur le réseau.

### 3.4 Actions sur un item

Les entrées brutes (clic gauche, clic droit, molette, clic milieu) sont traduites en actions par le layout. Valeurs par défaut proposées :

| Entrée | Action par défaut |
| --- | --- |
| Clic gauche | `advance` : progression + 1 ; au max, revient à 0 |
| Clic droit | `retreat` : progression - 1 ; à 0, passe au max |
| Molette | [A] `scroll_forward` / `scroll_back` : un compteur avance ou recule, un item avec une marque change de marque (`cycle_mark` / `cycle_mark_back`), les autres items ne bougent pas. *(Retour de RawZ06 : la molette ne doit pas allumer ou éteindre un item par erreur.)* |
| Clic milieu | `cycle_mark` : marque suivante |

[A] La progression et les marques sont **cycliques** dans les deux sens : après le max on revient à 0, et avant 0 on passe au max. Pour un `counter`, le cycle se fait entre `min` et `max`.

Un layout peut remplacer ces correspondances item par item.

[A] Le **label d'une marque** (le donjon sous un médaillon) reçoit les mêmes entrées que l'item : on peut viser l'item ou son label.

---

## 4. TrackerState et Commands [P]

### 4.1 L'état du tracker

```
TrackerState {
    items: Map<ItemId, ItemState>   // seuls les items différents de leur état initial sont stockés
    hints: List<Hint>
    revision: u64                   // pour la synchro
}
```

### 4.2 Les commandes

Toute modification est une commande :

| Commande | Effet |
| --- | --- |
| `Advance(item)` / `Retreat(item)` | Change la progression. |
| `CycleMark(item, mark)` | Passe à la valeur suivante de la marque. |
| `SetItem(item, state)` | Fixe un état complet (utilisé par la synchro et le chargement). |
| `AddHint(hint)` / `EditHint(id, hint)` / `RemoveHint(id)` | Gère les hints. |
| `Reset` | Remet tout à l'état initial. |
| `ChangeComposition(...)` | Ajoute, retire, masque un layout, modifie la disposition ou un setting. Partagée dans une room (§8). |

Conséquences :

- **Annuler / rétablir** : on garde l'historique des états avant chaque commande.
- **Synchro** : le client transforme sa commande en `SetItem` avec l'état **absolu** résultant. Recevoir deux fois le même message ne change rien, et deux clients qui cliquent en même temps convergent sur la dernière valeur reçue par le serveur.
- **Tests** : un test = un état de départ, une suite de commandes, un état attendu.

### 4.3 Liens entre items (fusion OoTxMM, 02 B-C7)

Une composition peut déclarer que plusieurs items **partagent** un même état : `oot/hookshot = mm/hookshot`. Le domaine résout chaque identifiant lié vers un état unique. Par défaut, aucun lien.

---

## 5. Hints [P]

### 5.1 Types de hints

Définis par le jeu, pour que le modèle ne soit pas propre à OoTR. Pour OoTR :

| Type | Contenu | Exemple |
| --- | --- | --- |
| `woth` | une zone | Deku Tree is on the Way of the Hero |
| `barren` | une zone | Gerudo Valley is barren |
| `path` | une zone + un objectif | Fire Temple is on the path to Volvagia |
| `always` | un emplacement **fixé par le layout** + un item | Frogs 2 → Hookshot |
| `sometimes` | un emplacement **choisi dans une liste finie** + un item | Anju's Chickens → Bow |
| `dual` | deux emplacements de la liste + leurs items | Frogs 1 & 2 → Bow, Hookshot |
| `item` | un item + une zone | the Bow is in Spirit Temple |
| `free` | texte libre | |

### 5.2 Un hint saisi

```
Hint {
    id:        HintId
    kind:      HintKindId              // oot/woth
    zone:      Option<ZoneId>
    goal:      Option<GoalId>          // pour path
    locations: Vec<(LocationId, Option<ItemId>)>  // 1 pour always / sometimes, 2 pour dual
    item:      Option<ItemId>          // pour le type item
    text:      Option<String>          // texte libre, toujours possible en complément
    marked:    bool                    // zone explorée, hint traité
}
```

[A] Chaque champ de liste (zone, objectif, emplacement, item) accepte aussi un **texte libre** à la place d'une entrée de la liste : l'autocomplétion aide, elle n'interdit pas (retour de RawZ06). Une valeur écrite est lue comme une entrée si c'est l'identifiant d'une entrée de la liste, sinon comme un texte libre.

### 5.3 Où vivent les hints [P]

Choix fait pendant le développement de M4, à valider :

- Un hint est rangé dans une **ligne d'une liste de hints** (`HintSlot` = nom de liste + numéro de ligne). La liste est déclarée par le nœud `hints` d'un layout (`list:`, par défaut le premier type). Deux layouts qui affichent la même liste montrent les mêmes hints.
- Un hint est écrit, ou effacé, en entier (`SetHint`, un hint vide efface la ligne) ; `ToggleHintDone` le marque comme traité. Cela remplace `AddHint` / `EditHint` / `RemoveHint` du §4.2.
- Le hint garde son jeu (`game`), son type, une valeur par champ du type (vide tant qu'elle n'est pas remplie), une note libre et `done`.

Les listes proposées à la saisie (zones, objectifs, emplacements, items) viennent du jeu : la saisie se fait dans un tableau, une case par champ, avec **autocomplétion** dans la liste du champ (02, B-H3 ; 07 §3.5). [A] Pas d'autocomplétion dans une case explicitement libre (champ `text`, type `free`). [A] Un champ texte libre reste toujours disponible, pour un emplacement absent de la liste ou une précision.

---

## 6. Layout [P]

Un arbre de nœuds, sans aucun état propre : il lit le `TrackerState` et émet des commandes.

| Nœud | Rôle |
| --- | --- |
| `row`, `column` | Enchaîne ses enfants horizontalement ou verticalement. |
| `grid` | Grille de N colonnes. |
| `item` | Affiche un item (image de l'étape courante, opacité si non obtenu, texte, marque). |
| `text` | Texte fixe (titre de section). |
| `image` | Image décorative. |
| `hints` | Liste des hints d'un ou plusieurs types. |
| `note` | Zone de texte libre (sauvegardée). |
| `popup` | Groupe d'items qui s'ouvre au clic sur un item (ancien sous-menu). |
| `link` | Ouvre une URL. |
| `spacer` | Espace vide. |

Propriétés communes : espacement, alignement, taille, style, et **`visible_if`** (condition sur l'état d'un item ou un setting : remplace les anciens ActiveItems / InactiveItems).

Les détails (syntaxe, composants réutilisables, thèmes) appartiennent au document 05.

---

## 7. Composition et settings [P]

### Composition

```
Composition {
    layouts:  List<LayoutRef>        // ex. oot-standard/compact, oot-standard/keys
    hidden:   Set<LayoutRef>         // masqués pour l'instant (02, B-C2)
    docking:  DockTree               // disposition dans la fenêtre (02, B-C3)
    links:    List<ItemLink>         // fusions entre jeux (§4.3)
    settings: Map<SettingId, Value>  // settings de la seed (§7)
}
```

`DockTree` est un arbre de découpages : une zone est soit un layout, soit une division horizontale ou verticale de deux zones. [A] Sans proportion : les layouts gardent leur taille fixe (05 §6.5), une zone mesure ce que mesurent ses layouts collés les uns aux autres, et le tracker la somme de ses zones. Un layout peut aussi être détaché dans sa propre fenêtre (Should).

Une composition s'enregistre comme **preset** (02, B-C8).

### Settings de seed (Should)

Le jeu déclare ses settings (`oot/keysanity: bool`, `oot/mq-dungeons: 0..12`…). Les layouts et les compositions les utilisent dans `visible_if`, ou pour ajouter un layout (« si keysanity, ajouter le layout des clés »).

---

## 8. Room

- [A] **Tout est partagé, tout le monde voit la même chose** : l'état des items, les **hints**, et la **composition entière** (layouts, layouts masqués, disposition, liens, settings). Un changement de composition fait par un participant s'applique chez tous.
- [P] Seul le **zoom** (07 §3.3) reste propre à chacun : tout le monde voit le même tracker, à la même taille de définition, agrandi ou non selon son choix.
- [A] **Une room = un seul état = un coureur.** Pour un restream à plusieurs coureurs, on ouvre une room par coureur.
- [A] **Pas de limite de participants** : n'importe qui ayant le nom de la room (et son mot de passe, s'il y en a un) peut la rejoindre et modifier l'état.
- [A] **Mot de passe facultatif**, choisi à la création de la room, pour empêcher les intrus de la rejoindre.
- [A] Chaque participant a un **nom affiché**, visible par les autres participants.
- [P] Le reste (connexion, révisions, reprise après coupure, version du protocole) est dans l'adaptateur de synchro (06).

---

## 9. Questions ouvertes

1. ~~Clic au maximum~~ : cyclique dans les deux sens (§3.4).
2. ~~Hints dans une room~~ : partagés (§8).
3. ~~Layouts dans une room~~ : tout le monde voit la même chose, composition comprise (§8).
4. ~~Participants~~ : aucune limite (§8).
5. ~~Plusieurs coureurs~~ : une room par coureur (§8).

---

## 10. Suite du cahier des charges

| Document | Contenu |
| --- | --- |
| 05 — Format des packs | Structure des dossiers, syntaxe YAML des jeux, layouts, thèmes, composants ; règles de validation. |
| 06 — Architecture technique | Crates, interface WASM ↔ rendu, arbre de vue, protocole de synchro, CI. |
| 07 — Interface | Écrans : accueil, choix de la composition, tracker, disposition, saisie des hints, rooms. |
| 08 — Plan de réalisation | Découpage de la v1 en tickets, ordre de livraison. |
