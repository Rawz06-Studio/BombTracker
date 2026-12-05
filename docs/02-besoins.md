# RawZTracker — 02. Besoins et manques

> Étape 2 : définir le besoin à partir des manques de l'existant.
> Document de travail, à compléter au fil des discussions.
> Légende : **[A]** = besoin exprimé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.

Rappel de l'existant : le tracker en ligne est en **VueJS**, le tracker hors ligne en **Python** (LinSoTracker). La version Rust analysée dans [01-analyse-existant.md](01-analyse-existant.md) était un PoC.

---

## 1. Format des fichiers (exit le JSON)

### Manques constatés

| # | Manque | Origine |
| --- | --- | --- |
| F1 | Difficile à lire et à écrire : tout se place **au pixel près**. | [A] |
| F2 | Nommage incohérent : PascalCase, camelCase, fautes (`Datas`), clés ambiguës (`valueMax` / `maxValue`). | [A] |
| F3 | Structure incohérente : tantôt clé/valeur, tantôt **tableau de taille fixe** dont la position fait le sens. | [A] |
| F4 | Trop **verbeux** (RGB décomposé, blocs répétés à l'identique). | [A] |
| F5 | **God file** répétitif : un seul fichier de 2 000 à 4 700 lignes, des packs copiés-collés entre eux. | [A] |
| F6 | Images : uniquement des **planches de sprites** désignées par ligne/colonne ; impossible d'avoir un dossier avec une image par item. | [A] |
| F7 | IDs numériques à maintenir à la main. | [P] |
| F8 | Conditions de logique en chaînes Python, non vérifiées au chargement. | [P] |
| F9 | Aucune erreur claire : un nom mal écrit casse silencieusement. | [P] |

### Besoins

- **B-F1** [A] Un format **concis et lisible**, écrit à la main sans douleur.
- **B-F2** [A] Un placement par **flux** (lignes, colonnes, grilles, espacements, alignements) ; le placement absolu reste possible mais devient l'exception.
- **B-F3** [A] Conventions uniformes : un seul style de nommage, vocabulaire en anglais correct, pas de structure positionnelle.
- **B-F4** [A] **Découpage en plusieurs fichiers** : données du jeu, layouts, thème, logique, chacun dans son fichier ; inclusion et réutilisation au lieu du copier-coller.
- **B-F5** [A] **Images permissives** : une image par item (`items/hookshot.png`), une planche de sprites, du SVG, au choix et mélangeables. Référence par **nom**, pas par coordonnées.
- **B-F6** [P] Composants et variables : définir une fois « un item de donjon » ou « une couleur d'accent » et le réutiliser.
- **B-F7** [P] **Validation au chargement** avec des erreurs qui donnent le fichier, la ligne et la cause (item inconnu, image manquante, condition invalide).
- **B-F8** [P] **Rechargement à chaud** : on modifie le fichier, le tracker se met à jour immédiatement.
- **B-F9** [P] Schéma publié pour l'**autocomplétion** dans l'éditeur (VS Code).
- **B-F10** [A] **On repart à zéro.** Pas de convertisseur des anciens templates LinSo / restream. **L'ancien format ne doit avoir aucun impact sur les choix de conception.** Un traducteur pourra éventuellement être écrit plus tard, comme outil indépendant, sans contrainte sur le nouveau format.

### Format retenu : YAML [A]

Critère principal [A] : le format doit être **maîtrisable par tous les joueurs** qui créent des layouts, pas seulement par les développeurs. KDL et DSL maison sont écartés pour cette raison.

Entre YAML et TOML, on retient **YAML** pour tous les fichiers (un seul format à apprendre) :

- un layout est un **arbre** (panneau > ligne > grille > items). YAML écrit un arbre par simple indentation ;
- TOML est excellent pour une configuration plate, mais devient illisible dès qu'on imbrique (`[[layout.children.children]]`).

Garde-fous contre les pièges du YAML [P] :

- parseur **YAML 1.2** strict : `no`, `off`, `yes` restent du texte, pas des booléens ;
- **schéma publié** : autocomplétion, documentation au survol et soulignement des erreurs dans VS Code (extension YAML de Red Hat) ;
- sous-ensemble volontairement réduit : pas d'ancres `&` / `*`, pas de tags. La réutilisation passe par nos propres composants ;
- erreurs du tracker en français clair, avec fichier et ligne.

Esquisse (pas une spécification) :

```yaml
# games/oot/items.yaml : les données, sans aucune position
hookshot:      { stages: [hookshot, longshot] }
bomb-bag:      { values: [0, 20, 30, 40] }
forest-medallion: { label: dungeon }
gold-skulltula: { counter: 100 }

# layouts/compact.yaml : la présentation
name: Compact
theme: dark
content:
  - row: [deku-stick, deku-nut, bomb-bag, bow, fire-arrow]
  - grid:
      columns: 6
      items: [forest-medallion, fire-medallion, water-medallion,
              spirit-medallion, shadow-medallion, light-medallion]
```

Le même layout en TOML, pour comparaison :

```toml
name = "Compact"
theme = "dark"

[[content]]
row = ["deku-stick", "deku-nut", "bomb-bag", "bow", "fire-arrow"]

[[content]]
[content.grid]
columns = 6
items = ["forest-medallion", "fire-medallion", "water-medallion",
         "spirit-medallion", "shadow-medallion", "light-medallion"]
```

---

## 2. Fonctionnalités

### 2.1 Hints [A]

- **B-H1** [A] Gérer les hints.
- **B-H2** [P] Hints **structurés** selon les types OoTR : Way of the Hero (WotH), Barren / Foolish, Path to (boss, Gold Skulltula…), hints d'emplacement (« Sometimes / Always »), hints d'objet, dual hints.
- **B-H3** [P] Saisie rapide : liste de zones avec recherche, glisser un item sur un hint, raccourcis clavier.
- **B-H4** [P] Les hints restent des **données de layout** comme le reste : chaque pack décrit les types de hints et les zones de son jeu.
- **B-H5** [?] Gossip stones sur une map, ou uniquement une liste ?

### 2.2 Composition de layouts [A]

Aujourd'hui, pour avoir A et B ensemble, il faut écrire un layout AB.

- **B-C1** [A] **Combiner des layouts** au lancement : « pour ma partie, je démarre le layout A + le layout B ». Exemples :
  - **OoTxMM** = layout OoT + layout MM ;
  - **Keysanity** = layout standard + layout des clés (en standard, on ne tracke pas les clés).
- **B-C2** [A] **Masquer / afficher** un layout pendant la partie si on n'en a pas besoin.
- **B-C3** [A] **Disposition paramétrable** : une fenêtre flexible où l'on choisit où va chaque layout (« tel layout à droite, tel autre en dessous »). Les layouts se **collent** les uns aux autres. [P] Modèle de type « docking » (découpage en zones gauche / droite / haut / bas, tailles réglables), la disposition étant enregistrée avec la composition.
- **B-C4** [P] Chaque layout peut aussi être **détaché dans sa propre fenêtre** (utile pour OBS).
- **B-C5** [A] Chaque **jeu a ses propres items** : le Hookshot d'OoT et celui de MM sont deux objets distincts. [P] Les items sont rangés par jeu (`oot/hookshot`, `mm/hookshot`).
- **B-C6** [P] Au sein d'un **même jeu**, un item affiché dans deux layouts est le même objet (le Hookshot d'OoT dans le layout compact et dans le layout hints). Cela suppose de séparer les **données du jeu** (items, checks) de la **présentation** (layouts).
- **B-C7** [A] **Fusion optionnelle** d'items entre jeux, pour les settings qui partagent un objet (OoTxMM : l'obtenir dans un jeu le donne dans l'autre). Activée par la composition, désactivée par défaut.
- **B-C8** [P] Une composition peut être **sauvegardée** comme preset (« Restream keysanity FR » = items + clés + hints, avec sa disposition).
- **B-C9** [P] Les **settings de la seed** (keysanity, MQ, tokensanity…) peuvent ajouter, afficher ou masquer des layouts automatiquement.

### 2.3 Store de layouts [A]

- **B-S1** [A] Un **store** pour parcourir et télécharger des layouts, comme les plugins Figma.
- **B-S2** [P] Fiche d'un pack : nom, auteur, captures, description, jeu, version, nombre de téléchargements.
- **B-S3** [P] **Versions et mises à jour** : on est prévenu quand un pack installé a une nouvelle version (c'était déjà le badge « mise à jour » de l'ancien menu).
- **B-S4** [P] **Dépendances** : un layout dépend d'un pack de données de jeu (« oot-items ≥ 2.0 ») et d'une version minimale du tracker.
- **B-S5** [A] Le store vit **sur GitHub**. RawZ06 **modère** et peut donner l'accès à des personnes de confiance.
- **B-S6** [P] Fonctionnement proposé :
  - un dépôt GitHub « registre » contient les packs (ou leurs références) ;
  - publier = ouvrir une **pull request** ; la CI valide le pack (schéma, images, références) ;
  - modérer = relire et fusionner la PR ; les modérateurs sont les personnes ayant les droits sur le dépôt ;
  - la CI génère un **index** (liste des packs, versions, captures) que l'application télécharge ;
  - pas de comptes ni de base de données à gérer de notre côté.
- **B-S7** [P] Badge **officiel** pour les packs maintenus par RawZ06 ou les modérateurs.
- **B-S8** [P] Fonctionne **hors ligne** : les packs installés restent utilisables sans réseau.

### 2.4 Redimensionnement [A]

- **B-R1** [A] Le tracker garde **sa taille de définition** : il ne suit pas la taille de la fenêtre, c'est la fenêtre qui prend la taille du tracker. Un **zoom** (x1, x1.5, x2), choisi dans le menu de la barre d'outils, l'agrandit à la demande. *(Retour de RawZ06 avant la 1.0 : remplace « tracker redimensionnable ».)*
- **B-R2** [P] ~~Deux comportements au choix par layout : mise à l'échelle ou reflow~~ : plus de `reflow`, puisque la fenêtre suit le tracker (05 §6.5).
- **B-R3** [P] Rendu net à toutes les tailles : SVG ou images haute résolution, pas de pixels flous (sauf choix du pixel art).
- **B-R4** [P] Fond transparent ou couleur unie pour l'incrustation OBS (chroma key).

### 2.5 Besoins existants à conserver [P]

- **Sync en ligne** : rooms partagées, mise à jour optimiste, révisions.
- Tous les comportements d'items existants (évolutions, compteurs, labels, sous-menus, drag & drop, go mode…), sous forme de primitives composables.
- **Maps et logique** : checks, conditions nommées, options de règles.
- Sauvegardes locales, reset, raccourcis clavier, sons.
- Dossier de layouts utilisateur (installés à la main).

### 2.6 Nouveaux besoins à discuter [P]

- **Mode race-legal** : coupe d'un coup la logique et les aides interdites en course.
- **Entrance tracking** (entrées mélangées).
- **Import des settings OoTR** (ou du spoiler log après la course) pour préconfigurer la composition.
- **Annuler / rétablir** (Ctrl+Z).
- **Rôles en ligne** : joueur, commentateur (lecture seule), plusieurs coureurs dans une même room de restream.
- **Langues** : [A] anglais d'abord (Must), français ensuite (Should, voire Could).
- **Autotracking** émulateur : plus tard, désactivé en course.
- **Éditeur visuel** de layout, en plus du format texte.

---

## 3. Technologie

### Contraintes

- **T1** [A] Remplacer **deux technos** (VueJS en ligne, Python hors ligne) par **une seule**.
- **T2** [A] **Native**, avec de **bonnes performances sur toutes les plateformes**.
- **T3** [A] Plateformes : Windows, macOS, Linux, navigateur (tracker en ligne et source navigateur OBS). **Mobile et tablette : hors périmètre** (won't have).
- **T4** [P] Le moteur de layout doit gérer le flux (flex / grille) : soit on le reçoit de la plateforme, soit on l'intègre.

### Options [P]

| Option | Pour | Contre |
| --- | --- | --- |
| **Tauri 2** : cœur en Rust, UI web (Vue ou Svelte) | Flex et grid CSS gratuits pour le moteur de layout ; même UI sur le desktop, le web et OBS ; compétences Vue réutilisées ; application légère (webview système) ; iOS et Android possibles. | Dépend de la webview de chaque système (petites différences de rendu). |
| **Rust natif** (egui, Slint ou iced) + WASM pour le web | Une seule base de code, performances maximales, déjà testé avec le PoC. | Moteur de layout et rendu du texte à construire (ou intégrer taffy) ; c'est ce qui a coûté cher dans le PoC. |
| **Flutter** | Vraiment natif partout, mobile compris, bon moteur de layout. | Dart, nouvelle techno ; web moins bon (canvas). |
| **Electron** | Écosystème web complet. | Lourd (≈150 Mo, beaucoup de RAM) ; contraire à T2. |

### Choix retenu : Tauri 2, moteur entièrement en Rust [A]

Principe [A] : **toute l'engine est en Rust**. Le web ne sert qu'à **afficher**, avec le moins de JavaScript possible.

```
┌──────────────────────── Webview (desktop) / navigateur / OBS ─────────────────────────┐
│  Rendu (TypeScript, quelques centaines de lignes)                                     │
│   - reçoit un arbre de vue déjà calculé → DOM + CSS flex/grid                         │
│   - renvoie les entrées brutes : clic gauche/droit, molette, drag, touches            │
└───────────────▲───────────────────────────────────────────────┬───────────────────────┘
                │ arbre de vue (diff)                           │ événements
┌───────────────┴───────────────────────────────────────────────▼───────────────────────┐
│  Engine Rust (compilé en WASM)                                                        │
│   lecture YAML + validation · modèle d'items · logique · hints · composition          │
│   sauvegardes · client de sync · calcul de l'arbre de vue                             │
└───────────────────────────────────────────────────────────────────────────────────────┘
        │ desktop uniquement : commandes Tauri (Rust natif)
        ▼
   fichiers et dossier de packs · surveillance des fichiers (rechargement à chaud)
   fenêtres multiples · menus natifs · téléchargements du store · mises à jour de l'app

Serveur (Rust, axum) : rooms de sync · hébergement de la version web
```

Décisions :

- [A] **Le même moteur WASM tourne partout**, y compris dans l'application desktop. Le web n'a pas de backend Tauri : si le moteur tournait en natif sur desktop, il faudrait maintenir deux chemins d'exécution. Avec un seul, le comportement est garanti identique sur desktop, en ligne et dans OBS. La partie native de Tauri se limite à ce que le navigateur ne sait pas faire (fichiers, fenêtres, menus).
- **Le rendu est « bête »** : il ne connaît ni les items, ni les règles, ni la logique. Il dessine l'arbre que l'engine lui donne et renvoie les clics. Toute la connaissance métier reste en Rust et se teste en Rust.
- **Types partagés générés** depuis Rust (ts-rs ou specta) : aucun type écrit à la main des deux côtés.
- Le moteur de layout, c'est le navigateur : le YAML devient des boîtes flex/grid. On n'écrit pas de moteur de layout.
- Le serveur reprend la base du PoC (axum, rooms, révisions) (le store est sur GitHub, voir §2.3).

Alternative écartée pour l'instant : une UI 100 % Rust (Leptos, Dioxus). Zéro JavaScript, mais un écosystème moins mûr et des compilations plus lentes. Pour un rendu de quelques centaines de lignes, le gain ne compense pas.

---

## 4. Questions ouvertes

1. ~~Format~~ : YAML retenu (§1).
1. ~~Techno~~ : Tauri 2 + engine Rust en WASM, rendu TypeScript minimal (§3).
1. ~~Reprise de l'existant~~ : départ à zéro, l'ancien n'influence rien (B-F10).
1. ~~Composition~~ : fenêtre flexible paramétrable, items séparés par jeu, fusion optionnelle (§2.2).
1. ~~Store~~ : sur GitHub, modéré par RawZ06 et des personnes de confiance (§2.3).
1. ~~Mobile / tablette~~ : hors périmètre (T3).
1. ~~Périmètre de la v1~~ : validé (§5).

---

## 5. Périmètre (validé)

Principe : la **v1 remplace les deux trackers actuels** (Vue en ligne, Python hors ligne) pour l'usage item tracker et restream. Ce qui ne sert pas ce but attend.

### Must — v1

| Domaine | Contenu |
| --- | --- |
| Socle | Engine Rust en WASM ; application Tauri Windows / macOS / Linux ; version web ; mises à jour automatiques ; guide d'installation. |
| Format | YAML ; fichiers séparés (données du jeu, layouts, thème) ; placement en flux ; une image par item ou planche ; références par nom ; validation avec fichier et ligne ; schéma VS Code ; rechargement à chaud. |
| Items | Primitives couvrant les comportements existants : on/off, étapes, paliers, compteur, label cyclique, sous-panneau, enfants selon l'état, go mode, lien. |
| Composition | Combiner des layouts ; masquer / afficher ; disposition paramétrable (zones, tailles) ; items rangés par jeu ; presets enregistrés. |
| Taille | Taille de définition fixe, zoom x1 / x1.5 / x2 à la demande. |
| Hints | Hints structurés (WotH, Barren, Path, emplacement) et texte libre. |
| En ligne | Rooms partagées comme aujourd'hui (mise à jour optimiste, révisions). |
| Confort | Sauvegardes, reset, annuler / rétablir, raccourcis clavier. |
| Langue | Interface en **anglais**. |
| Contenu | Pack officiel OoTR : données + layout compact + layout clés + layout hints (prouve la composition). |

### Should — v1.x, juste après

| Domaine | Contenu |
| --- | --- |
| Store | Registre GitHub, PR, CI de validation, index, mises à jour. En v1, installation manuelle dans le dossier de packs, mais le format de pack (version, dépendances) est déjà défini. |
| OBS | Layout détaché dans sa propre fenêtre ; fond transparent ou chroma. |
| Multi-jeux | Pack MM ; fusion optionnelle d'items entre jeux (OoTxMM). |
| Settings | Les settings de la seed ajoutent ou masquent des layouts. |
| Interaction | Drag & drop d'items (sur un hint, sur un autre item). |
| Divers | Sons ; traduction **française** (Should, voire Could). |

### Could — v2

Maps et logique (checks, conditions, mode race-legal) · suivi des entrées · import des settings / spoiler log OoTR · rôles dans les rooms (commentateur en lecture seule, plusieurs coureurs) · éditeur visuel de layout.

### Won't

Mobile / tablette · autotracking émulateur · convertisseur des anciens templates.
