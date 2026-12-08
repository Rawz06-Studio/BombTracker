# BombTracker — 08. Plan de réalisation

> Le périmètre de la v1 (02 §5) découpé en tickets, dans l'ordre de livraison.
> Un ticket = une PR = un merge commit = une ligne de changelog (03 §6). Le titre de chaque ticket est déjà le titre de sa PR.
> Légende : **[A]** = décidé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.

---

## 1. Principes du découpage [P]

1. **Tranche verticale d'abord** : le plus tôt possible, un vrai tracker s'affiche et réagit aux clics, sur desktop et sur le web. On enrichit ensuite, sans jamais casser ce qui marche.
2. **Un ticket est petit** : livrable en une PR relisible, avec ses tests.
3. **Chaque jalon se termine par une version utilisable**, même incomplète.
4. **Les packs officiels grandissent avec le code** : chaque fonctionnalité du format est démontrée dans `packs/`.

### Définition de « terminé » (pour chaque ticket)

- Le code respecte 03 (Clean Architecture, Rust explicite, règles de lint).
- Tests du comportement ajouté, CI verte.
- Doc mise à jour si le format, le protocole ou l'interface changent.
- La fonctionnalité est démontrée dans un pack officiel quand elle touche au format.

---

## 2. Vue d'ensemble

| Jalon | Objectif | Version à la fin |
| --- | --- | --- |
| M0 | Fondations : dépôt, CI, squelettes | `0.0.x` |
| M1 | Premier tracker visible et cliquable | |
| M2 | Format des packs complet, validation, rechargement à chaud | |
| M3 | Composition, disposition, sessions | |
| M4 | Hints | |
| M5 | Rooms en ligne | |
| M6 | Application complète : accueil, réglages, mises à jour, releases | |
| M7 | Pack OoTR officiel complet, finitions | **`1.0.x`** |

La mineure `y` augmente à chaque ticket `feat` (03 §7.1) : les numéros de version exacts dépendront du nombre de tickets livrés.

```
M0 ──▶ M1 ──▶ M2 ──▶ M3 ──▶ M4 ──▶ M6 ──▶ M7
                       └────▶ M5 ───┘
```

M5 (rooms) ne dépend que de M3 : il peut avancer en parallèle de M4.

---

## 3. Les tickets

### M0 — Fondations

Tickets techniques (`chore`, `ci`, `build`) : ils ne changent que le build.

| # | Titre | Contenu |
| --- | --- | --- |
| 0.1 | `chore: set up the cargo workspace and crates` | Les 9 crates vides (06 §2), `forbid(unsafe_code)`, lints du workspace (03 §5). |
| 0.2 | `ci: check format, lints and tests on pull requests` | Workflow PR : fmt, clippy, tests, titre Conventional Commits. |
| 0.3 | `build: compile the engine to wasm and bundle the web app` | `tracker-wasm` + Vite + `web/` ; une page qui charge le WASM. |
| 0.4 | `build: add the tauri desktop shell` | `tracker-desktop` ouvre une fenêtre qui affiche la même page. |
| 0.5 | `ci: version, changelog and release on merge` | Calcul `x.y.build`, git-cliff, tag, release GitHub (03 §7-8). |

### M1 — Premier tracker visible

| # | Titre | Contenu |
| --- | --- | --- |
| 1.1 | `feat(domain): add toggle, steps and counter items` | `ItemState`, progression cyclique (04 §3), tests. |
| 1.2 | `feat(domain): change items through commands` | `Advance`, `Retreat`, `SetItem`, `Reset` (04 §4). |
| 1.3 | `feat(pack): read a pack manifest, a game and its items` | `pack.yaml`, `game.yaml`, `items.yaml`, arbre de chargement (05 §2-4), erreurs avec fichier et ligne. |
| 1.4 | `feat(pack): load one image per item` | Résolution d'images par nom dans `images/` (05 §5). |
| 1.5 | `feat(pack): read layouts with rows, columns and grids` | Nœuds `row`, `column`, `grid`, `item`, `text`, `spacer`, formes courtes (05 §6). |
| 1.6 | `feat(view): build the view tree` | `tracker-view` : état + layout → arbre de vue (06 §4.2). |
| 1.7 | `feat(renderer): draw the view tree` | Renderer TypeScript : DOM, flex / grid, réconciliation par clé. |
| 1.8 | `feat: click items to change them` | Entrées brutes → commandes (06 §4.3), actions par défaut (04 §3.4). |
| 1.9 | `feat(host): load packs on desktop and on the web` | Ports `PackSource` et `AssetResolver` pour les deux hôtes (06 §3). |
| 1.10 | `feat(packs): add a first OoT compact layout` | Pack officiel minimal : items de base, layout compact. |

**Fin de M1** : le layout compact OoT s'affiche et réagit aux clics, sur desktop et dans le navigateur.

### M2 — Format complet

| # | Titre | Contenu |
| --- | --- | --- |
| 2.1 | `feat(domain): add marks to items` | Marques cycliques, `CycleMark`, `max` dépendant d'une marque. |
| 2.2 | `feat(pack): support sprite sheets` | `sheets.yaml`, cases nommées, détection d'ambiguïté. |
| 2.3 | `feat(pack): add themes and styles` | `themes/`, `style:`, polices, opacité et niveaux de gris des items manquants. |
| 2.4 | `feat(pack): include fragments` | `include:`, détection des boucles. |
| 2.5 | `feat(pack): show nodes conditionally` | `visible_if` structuré (05 §6.3). |
| 2.6 | `feat(pack): set item start states` | Clé `default`. |
| 2.7 | `feat(pack): add images, links, notes and popups` | Nœuds restants (05 §6.2). |
| 2.8 | `feat(pack): override item actions in layouts` | `on:` (05 §6.2). |
| 2.9 | `feat(pack): suggest close names in errors` | « did you mean… », avertissements (fichiers non référencés, images inutilisées). |
| 2.10 | `feat(cli): validate packs and generate the schema` | `tracker validate`, `tracker schema`, validation des packs officiels en CI. |
| 2.11 | `feat(desktop): reload packs when files change` | Surveillance, rechargement, dernière version valide conservée (06 §5). |
| 2.12 | `feat: show pack errors in a panel` | Panneau d'erreurs (07 §3.10). |
| 2.13 | `feat(view): scale or reflow layouts with the window` | `resize: scale / reflow` (05 §6.5). Remplacé par 7.7 : taille fixe et zoom. |

### M3 — Composition et sessions

| # | Titre | Contenu |
| --- | --- | --- |
| 3.1 | `feat(domain): combine several layouts in a composition` | Composition, items rangés par jeu (04 §7). |
| 3.2 | `feat(view): arrange layouts in docked zones` | Arbre de disposition, rendu en grille CSS avec séparateurs. |
| 3.3 | `feat: show and hide layouts` | Menu *Layouts* (07 §3.3). |
| 3.4 | `feat: arrange layouts by drag and drop` | Mode disposition (07 §3.4). |
| 3.5 | `feat(pack): read presets` | `presets/`, `arrangement` (05 §8). |
| 3.6 | `feat: save and reopen sessions` | Port `SaveStore`, sauvegarde automatique, format JSON versionné. |
| 3.7 | `feat: undo and redo` | Historique des commandes. |
| 3.8 | `feat: add the tracker toolbar and keyboard shortcuts` | Barre d'outils cachée par défaut, raccourcis (07 §4). |
| 3.9 | `feat: save a composition as a preset` | Depuis la barre d'outils et l'écran de composition. |

### M4 — Hints

| # | Titre | Contenu |
| --- | --- | --- |
| 4.1 | `feat(domain): add hints` | `Hint`, commandes `AddHint` / `EditHint` / `RemoveHint` (04 §5). |
| 4.2 | `feat(pack): define zones, goals, locations and hint kinds` | `game.yaml` (05 §4.1). |
| 4.3 | `feat(pack): add the hints node` | Nœud `hints`, emplacements Always en dur. |
| 4.4 | `feat: enter hints with the keyboard` | Fenêtre de saisie avec recherche (07 §3.5). Remplacée par 7.8 : saisie façon tableur. |
| 4.5 | `feat: add dual hints and free notes` | Deux emplacements, texte libre. |
| 4.6 | `feat: mark hints as done` | Marquer / effacer un hint. |
| 4.7 | `feat(packs): add the OoT hints layout` | Layout officiel de hints. |

### M5 — Rooms

| # | Titre | Contenu |
| --- | --- | --- |
| 5.1 | `feat(protocol): define the sync messages` | `tracker-protocol`, version du protocole (06 §6.2). |
| 5.2 | `feat(server): host rooms over websockets` | Rooms en mémoire, révisions, diffusion. |
| 5.3 | `feat(server): delete idle rooms` | `ROOM_IDLE_TIMEOUT`, 12 h par défaut. |
| 5.4 | `feat(server): protect rooms with a password` | Empreinte Argon2, limitation des tentatives. |
| 5.5 | `feat(server): limit abuse` | Taille des messages, nombre de rooms, débit. |
| 5.6 | `feat: join a room and sync items` | Client optimiste, `Snapshot`, `Update` (port `SyncTransport`). |
| 5.7 | `feat: sync hints and compositions` | Hints et composition partagés (04 §8). |
| 5.8 | `feat: reconnect to rooms automatically` | Reconnexion, changements non confirmés réappliqués. |
| 5.9 | `feat: show room status and participants` | Indicateur, noms affichés (07 §3.6). |
| 5.10 | `build: package the server with docker` | Image Docker, déploiement Dokploy / Traefik. |

### M6 — Application complète

| # | Titre | Contenu |
| --- | --- | --- |
| 6.1 | `feat: add the home screen` | Sessions récentes, presets, actions ; esprit du PoC, responsive (07 §3.1). |
| 6.2 | `feat: add the composition screen` | Choix des layouts (07 §3.2). |
| 6.3 | `feat: add the settings screen` | Réglages, raccourcis modifiables (07 §3.8). |
| 6.4 | `feat: add the packs screen` | Packs installés, ouvrir le dossier (07 §3.9). |
| 6.5 | `feat(desktop): keep the window on top and remember its size` | (07 §5). |
| 6.6 | `ci: build the desktop apps for every platform` | Matrice Windows / macOS / Linux, signature locale macOS. |
| 6.7 | `feat(desktop): update the app automatically` | Updater Tauri, manifeste signé, fenêtre de mise à jour (06 §9, 07 §3.11). |
| 6.8 | `docs: add the installation guide` | En anglais, avec captures (06 §9). |

### M7 — Pack officiel et finitions

| # | Titre | Contenu |
| --- | --- | --- |
| 7.1 | `feat(packs): complete the OoT items` | Tous les items OoTR, images. |
| 7.2 | `feat(packs): add the OoT keys layout` | Démontre la composition « keysanity ». |
| 7.3 | `feat(packs): add the OoT standard and keysanity presets` | Presets prêts à l'emploi, avec leur disposition (05 §8). |
| 7.6 | `feat: design the definitive logo` | [A] Le projet s'appelle **BombTracker** (futur site : bombtracker.rawz06.fr). Icône simple en SVG, deux couleurs : bombe blanche sur fond bleu marine `#14254A`, comme les bombes bleues d'Ocarina of Time, sans copier leur dessin (`assets/brand/icon.svg`). Le nom du logo est dessiné en tracés (Outfit Bold, avec son crénage) : il ne dépend plus de la police. |
| 7.7 | `feat!: keep the tracker at its defined size and zoom on demand` | [A] Retour de RawZ06. Taille de définition, zoom x1 / x1.5 / x2 dans la barre d'outils, la fenêtre suit le tracker ; retrait de `resize`, `columns: auto`, des séparateurs et des pourcentages de disposition (05 §6.5, 07 §3.3, §5). |
| 7.8 | `feat!: enter hints like in a spreadsheet` | [A] Retour de RawZ06. Une case = une entrée, autocomplétion sauf dans les cases libres (07 §3.5, 04 §5.3). |
| 7.9 | `feat: choose a preset or a composition when joining a room` | [A] Retour de RawZ06. Plus seulement le premier preset (07 §3.1). |
| 7.10 | `feat(packs)!: split the official pack into oot and oot-compact` | [A] Retour de RawZ06. `oot` : le jeu, OoT64, clés, hints, notes, presets ; `oot-compact` : les layouts Compact seulement (05 §2). |
| 7.11 | `feat(pack): crop backgrounds` | [A] Retour de RawZ06. `crop` dans `backgrounds/*.yaml`, pour coller un layout sous OoT64 sans bord (05 §6.6). |
| 7.12 | `feat: list open rooms on the home screen` | [A] Retour de RawZ06. Section *Online sessions*, messages `ListRooms` / `Rooms` (07 §3.1, 06 §6.2-6.3). |
| 7.13 | `feat: add a design system with tailwind` | [A] Retour de RawZ06. Tailwind v4, jetons, composants communs ; maquette de l'accueil validée d'abord, puis tous les écrans hors tracker (07 §6). |
| 7.14 | `feat(desktop): use native dialogs and windows` | [A] Retour de RawZ06. Confirmations natives (`tauri-plugin-dialog`), Create/Join room, choix du preset et mise à jour dans de vraies fenêtres (07 §5). |
| 7.15 | `feat: install packs from the store` | [A] Retour de RawZ06. Registre `BombTracker-packs`, index sur GitHub Pages, installation dans `Documents/BombTracker/packs` ou IndexedDB, onglet *Store* (06 §8, 07 §3.9). |
| 7.16 | `ci: publish the store index` | [A] Dans `BombTracker-packs` : validation des PR, `index.json` et fichiers publiés sur GitHub Pages (06 §8). |
| 7.17 | `feat: download packs from an unofficial store` | [A] Retour de RawZ06. Réglage *Pack store* (adresse d'un store ou d'un dépôt GitHub, *Use official*), bandeau *Unofficial store* dans l'onglet *Store* (06 §8, 07 §3.8, §3.9). |
| 7.4 | `docs: write the pack author guide` | Guide en anglais pour écrire un pack (format, exemples, erreurs fréquentes). |
| 7.5 | `feat!: release 1.0` | Passage à la majeure `1` : lancement manuel du workflow *Release* avec l'option *major* (03 §7.1). |

---

## 4. Après la v1 (Should, 02 §5)

Ordre proposé, à revoir après la 1.0 :

1. Fenêtre détachée et fond transparent / chroma pour OBS.
2. Pack MM et fusion d'items (OoTxMM).
3. Settings de seed qui ajoutent ou masquent des layouts.
4. Drag & drop d'items.
5. ~~Store GitHub~~ : avancé avant la 1.0 (7.15, 7.16).
6. Sons.
7. Traduction française.

---

## 5. Questions ouvertes

1. ~~Point de départ open source~~ : [A] **au MVP viable** (et non plus à la fin de M0). D'ici là : phase pré-alpha, commits directs sur `main`. RawZ06 réduit l'historique à la main, puis le workflow PR, le versioning et le changelog s'appliquent (03 §6.0).
2. ~~Suivi des tickets~~ : [A] **issues GitHub**, un milestone par jalon. Ce document reste la vue d'ensemble ; les issues portent le suivi.
3. ~~Ordre des jalons~~ : [A] validé.
