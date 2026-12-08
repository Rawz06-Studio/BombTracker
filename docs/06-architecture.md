# BombTracker — 06. Architecture technique

> Comment le code est organisé et comment les morceaux communiquent.
> Applique les décisions de 02 §3 (Tauri, engine Rust en WASM partout, rendu TypeScript minimal) et les règles de 03 (Clean Architecture, une crate par couche).
> Légende : **[A]** = décidé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.

---

## 1. Vue d'ensemble

```
┌────────────────────── Webview Tauri  /  navigateur  /  source OBS ──────────────────────┐
│                                                                                          │
│  renderer/ (TypeScript)              host/ (TypeScript)                                  │
│   arbre de vue → DOM + CSS            web.ts   : fetch, localStorage, WebSocket          │
│   entrées → engine                    tauri.ts : fichiers, fenêtres, surveillance        │
│        ▲            │                        ▲                                           │
│        │ ViewTree   │ Input                  │ appels de l'hôte (lire un fichier…)       │
│  ┌─────┴────────────▼────────────────────────┴───────────────────────────────────────┐   │
│  │ tracker-wasm  (engine Rust compilé en WASM)                                       │   │
│  │   tracker-application ─ tracker-domain                                            │   │
│  │   tracker-pack · tracker-view · tracker-protocol                                  │   │
│  └───────────────────────────────────────────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────────────────────────────────────────┘
         │ desktop uniquement                                │ WebSocket
         ▼                                                   ▼
  tracker-desktop (Tauri, Rust natif)                 tracker-server (axum)
   fichiers · surveillance · fenêtres                  rooms · version web
   menus · mises à jour                                (ne lit aucun pack)
```

Principes :

- [A] **Un seul engine, en WASM, partout.** Le code natif de Tauri ne fait que ce que le navigateur ne sait pas faire.
- [P] **Le renderer et l'hôte sont les seules parties en TypeScript.** Ni l'un ni l'autre ne contient de règle métier.
- [P] **Le serveur ne connaît aucun jeu.** Grâce à l'état générique des items (04 §3.3), il stocke et diffuse des états sans charger de pack.

---

## 2. Organisation du dépôt [P]

```
BombTracker/
├── Cargo.toml                 # workspace Rust
├── crates/
│   ├── domain/                # tracker-domain       couche 1
│   ├── application/           # tracker-application  couche 2
│   ├── pack/                  # tracker-pack         couche 3 : YAML → domaine, validation, schéma
│   ├── view/                  # tracker-view         couche 3 : domaine → arbre de vue
│   ├── protocol/              # tracker-protocol     couche 3 : messages de synchro
│   ├── wasm/                  # tracker-wasm         couche 4 : API exposée au TypeScript
│   ├── desktop/               # tracker-desktop      couche 4 : application Tauri
│   ├── server/                # tracker-server       couche 4 : serveur de rooms
│   └── cli/                   # tracker-cli          couche 4 : valider un pack, générer le schéma
├── web/
│   ├── renderer/              # arbre de vue → DOM
│   ├── host/                  # web.ts, tauri.ts
│   └── index.html
├── packs/                     # vide : les packs sont dans le store ; dossier de travail des auteurs en dev
├── docs/
└── .github/workflows/
```

### Crates et dépendances

| Crate | Couche | Rôle | Dépend de |
| --- | --- | --- | --- |
| `tracker-domain` | 1 | Items, état, commandes, hints, layouts, composition | rien |
| `tracker-application` | 2 | Cas d'usage ; ports (traits) vers l'extérieur | `domain` |
| `tracker-pack` | 3 | Lecture YAML, validation avec positions, génération du schéma JSON | `application`, `domain` |
| `tracker-view` | 3 | Calcule l'arbre de vue à partir de l'état et des layouts | `application`, `domain` |
| `tracker-protocol` | 3 | Messages de synchro, sérialisation | `domain` |
| `tracker-wasm` | 4 | Assemble tout, expose l'API au TypeScript | toutes les crates 1-3 |
| `tracker-desktop` | 4 | Fenêtres, fichiers, surveillance, menus, mises à jour | `pack` (lecture du dossier de packs) |
| `tracker-server` | 4 | Rooms WebSocket, version web | `protocol`, `domain` |
| `tracker-cli` | 4 | `tracker validate <pack>`, `tracker schema` (CI et store) | `pack`, `domain` |

Séparer `pack`, `view` et `protocol` en trois crates permet au serveur de ne dépendre que du protocole : il ne compile ni le lecteur YAML ni le calcul de vue.

---

## 3. Les ports : ce que l'engine demande à l'extérieur [P]

Définis comme traits dans `tracker-application` (inversion des dépendances, 03 §2.2). Chaque plateforme fournit son implémentation.

| Port | Rôle | Web | Desktop |
| --- | --- | --- | --- |
| `PackSource` | Lister les packs, lire un fichier d'un pack | `fetch` vers le serveur | commande Tauri → disque |
| `SaveStore` | Lire / écrire les sauvegardes et préférences | IndexedDB | commande Tauri → disque |
| `SyncTransport` | Ouvrir une room, envoyer, recevoir | WebSocket du navigateur | WebSocket du navigateur (la webview en a un) |
| `AssetResolver` | Transformer un nom d'image en URL affichable | URL du serveur | protocole d'assets de Tauri |
| `Clock` | L'heure (expiration, horodatage des sauvegardes) | `Date` | `Date` |

Côté WASM, ces ports sont implémentés par des **fonctions TypeScript injectées** au démarrage (`host/web.ts` ou `host/tauri.ts`). L'engine ne sait pas sur quelle plateforme il tourne.

---

## 4. Engine ↔ renderer

### 4.1 L'API WASM [P]

Volontairement petite :

| Appel | Sens | Rôle |
| --- | --- | --- |
| `start(host)` | TS → WASM | Démarre l'engine avec les fonctions de l'hôte. |
| `open_composition(preset)` | TS → WASM | Charge les packs nécessaires et ouvre une composition. |
| `input(event)` | TS → WASM | Transmet une entrée brute (§4.3). |
| `on_view(callback)` | WASM → TS | Appelé avec un nouvel arbre de vue à chaque changement. |
| `on_message(callback)` | WASM → TS | Erreurs de pack, état de la connexion, notifications. |

Les types échangés sont **générés depuis Rust** (03 §2) : aucun type n'est écrit deux fois.

### 4.2 L'arbre de vue [P]

L'engine calcule un arbre **entièrement résolu** : le renderer n'a rien à décider.

```
ViewNode {
    key:      String          // stable d'un rendu à l'autre (ex. "compact/row-2/hookshot")
    kind:     Row | Column | Grid | Item | Text | Image | Hints | Note | Link | Spacer | Dock | Popup
    style:    ResolvedStyle   // taille, espacement, couleurs, opacité, niveaux de gris, police…
    image:    Option<ImageRef>  // URL + découpe éventuelle dans une planche
    text:     Option<String>
    children: Vec<ViewNode>
}
```

- L'engine envoie l'**arbre complet** à chaque changement. Le renderer compare par `key` et ne touche que les éléments du DOM qui ont changé. Un tracker fait quelques centaines de nœuds : c'est négligeable.
- `Row`, `Column`, `Grid` deviennent du CSS flex / grid ; `Dock` devient une grille CSS dont chaque zone a la taille de ses layouts.
- Une case de planche de sprites devient une image CSS avec `background-position`.
- Les polices du thème sont déclarées avec `@font-face` à l'ouverture de la composition.

### 4.3 Les entrées [P]

Le renderer envoie des entrées **brutes**, sans les interpréter :

```
Input =
    Pointer { key, button: Left | Right | Middle }
  | Wheel   { key, direction: Up | Down }
  | Drop    { source_key, target_key }                 // Should
  | Key     { code, ctrl, shift, alt, meta }
  | Text    { key, value }                             // note, champ libre d'un hint
```

C'est l'engine qui décide de l'effet de chaque entrée, selon le layout (04 §3.4 et `on:` en 05 §6.2). En pratique, l'arbre de vue donne pour chaque item l'action de chaque entrée (clic gauche = `advance`, clic milieu = `cycleMark`, déclencheur de popup = `togglePopup`…). Le renderer renvoie cette action telle quelle avec l'identifiant de l'item, sans l'interpréter :

```
Input =
    Item { item, action }       // l'action lue dans l'arbre de vue pour cette entrée
  | Note { note, text }
  | ClosePopup                  // clic en dehors d'un popup ouvert
  | Reset
```

Les raccourcis clavier (annuler, rétablir, reset) sont aussi décidés par l'engine.

### 4.4 Taille du renderer

Objectif : **quelques centaines de lignes de TypeScript**, sans framework d'interface. Si la réconciliation du DOM devient trop compliquée à maintenir, on prendra une petite bibliothèque dédiée plutôt qu'un framework complet.

---

## 5. Chargement des packs et rechargement à chaud [P]

1. L'engine lit `pack.yaml` via `PackSource`, puis suit l'arbre de références (05 §2).
2. `tracker-pack` convertit le YAML en structures intermédiaires **qui gardent la position** (fichier, ligne, colonne) de chaque valeur, puis en types du domaine. Toutes les erreurs sont collectées, pas seulement la première.
3. Si le pack est valide, la composition est (re)construite et l'état existant est conservé pour les items qui existent toujours.

Rechargement à chaud (desktop) :

- [A] L'application ne livre plus de pack : `oot` et `oot-compact` sont dans le store. Au premier lancement sans aucun pack, elle installe `oot` depuis le store ; hors ligne, l'accueil renvoie vers *Packs › Store*. Le mécanisme des packs livrés reste (dossier `packs/` du dépôt), vide.
- L'app desktop lit les packs livrés (aucun aujourd'hui) et ceux de `Documents/BombTracker/packs`. Un pack de ce dossier **remplace** le pack officiel du même nom : pour modifier un pack officiel, on en copie le dossier là. En développement (`pnpm desktop`), les packs officiels sont lus directement dans `packs/` du dépôt.
- `tracker-desktop` surveille ces dossiers ; la version web en développement (`pnpm dev`) fait de même via Vite.
- À chaque modification, l'engine recharge le pack. **S'il contient des erreurs, l'ancienne version reste affichée** et un panneau liste les erreurs ; dès que le fichier est corrigé, le tracker se met à jour.

---

## 6. Synchronisation en ligne [P]

### 6.1 Principes

- [A] **Les rooms sont facultatives** : le tracker fonctionne entièrement sans room ni connexion. La synchro ne s'active que lorsqu'on rejoint une room.
- WebSocket, messages JSON (lisibles au débogage).
- Le serveur garde **l'état de référence** de chaque room et lui attribue un numéro de **révision**.
- Les clients appliquent leurs changements tout de suite (mise à jour optimiste) et se recalent sur ce que le serveur renvoie, comme dans le PoC (01 §2.6).
- Les changements envoyés sont des **états absolus** (04 §4.2) : recevoir deux fois le même message ne change rien.
- [P] Le moteur compare la session avant et après chaque action locale et envoie les différences ; l'hôte TypeScript ne fait que transporter les textes du WebSocket (`joinRoom`, `roomReceive`, `roomOutbox`…).
- [P] **Annuler ne reprend que ses propres changements** : un changement reçu d'un autre participant est appliqué aussi à tout l'historique d'annulation. Une composition reçue remplace celle de tout l'historique : on n'annule pas la disposition des autres.

### 6.2 Messages

| Client → serveur | Contenu |
| --- | --- |
| `Hello` | version du protocole (03 §7.3), version du tracker |
| `ListRooms` | demande la liste des rooms ouvertes (accueil, 07 §3.1) |
| `Join` | nom de la room, mot de passe (facultatif), nom affiché du participant ; composition et mot de passe choisi si la room est nouvelle ; `mode` : `create` (refusé si la room existe : `roomExists`), `join` (refusé si elle n'existe pas : `noSuchRoom`) ou `joinOrCreate` (retour après une coupure, et valeur des anciens clients) |
| `SetItem` | identifiant, `ItemState` |
| `SetHint` / `RemoveHint` | hint complet / identifiant |
| `SetComposition` | composition complète (layouts, disposition, liens, settings) |
| `Reset` | |

| Serveur → client | Contenu |
| --- | --- |
| `Welcome` / `Refused` | accepté, ou refusé avec la raison (version incompatible, mot de passe incorrect, room pleine…) |
| `Participants` | liste des noms affichés, envoyée à chaque arrivée ou départ |
| `Rooms` | réponse à `ListRooms` : pour chaque room ouverte, son nom, s'il y a un mot de passe, le nombre de participants et le titre de sa composition |
| `Snapshot` | état complet de la room, composition, révision (à la connexion et à la reconnexion) |
| `Update` | un changement, sa révision, l'identifiant de la connexion qui l'a fait |

### 6.3 Rooms

- Créées au premier `Join`, nom insensible à la casse.
- [A] **Mot de passe facultatif**, fixé par le créateur :
  - le serveur n'en garde qu'une **empreinte** (hachage salé, par exemple Argon2), jamais le mot de passe en clair ;
  - il circule uniquement sur une connexion chiffrée (`wss://`, HTTPS assuré par Traefik) ;
  - les tentatives sont limitées par connexion et par adresse, pour empêcher de le deviner ;
  - il n'est **pas inclus** dans le lien de la room : on le transmet séparément.
- Tous les participants doivent avoir les **packs de la composition** (mêmes identifiants, versions compatibles). Il manque un pack : le client l'affiche (« install oot-standard 1.2 ») ; avec le store (Should), il propose de le télécharger.
- Pas de limite de participants (04 §8). Limites techniques anti-abus : taille des messages, nombre de rooms, débit par connexion.
- [P] Valeurs choisies pour la v1 (à confirmer par RawZ06) :
  - message de 256 Ko au plus ; au-delà de 600 messages en 10 secondes (une session restaurée en envoie beaucoup d'un coup), la connexion est refusée (`TooFast`) et fermée ; vider tout l'état s'envoie comme un seul `Reset` ;
  - 5 mauvais mots de passe par connexion (`TooManyAttempts`, puis fermeture) et 20 par adresse sur 10 minutes ;
  - derrière Traefik, l'adresse du joueur est la **dernière** entrée de `X-Forwarded-For` (celle qu'ajoute le proxy ; les précédentes peuvent être forgées) ;
  - nom de room : 64 caractères au plus ; nom de participant : tronqué à 32 caractères ;
  - un participant trop lent pour suivre (plus de 256 messages en retard) est déconnecté ; il se reconnecte et reçoit un `Snapshot`.
- [A] **Liste des rooms ouvertes** : l'accueil les affiche (07 §3.1). [P] Une room protégée y figure avec un cadenas, mais ni ses participants ni son contenu ne sont donnés. Le serveur ne lit pas les packs : le titre de la composition est fourni par le client qui l'envoie.
- [A] **Gardées en mémoire uniquement** (perdues si le serveur redémarre).
- [A] **Supprimées après une période sans activité**, réglable par variable d'environnement : `ROOM_IDLE_TIMEOUT`, **12 h par défaut**. Toute modification de l'état remet le compteur à zéro.
- Reconnexion automatique : le client renvoie `Join`, reçoit un `Snapshot` et réapplique ses changements non confirmés.

### 6.4 Fenêtres détachées (Should)

Une fenêtre détachée (pour OBS) doit montrer le même état que la fenêtre principale. Proposition : réutiliser le protocole de synchro sur un **canal local** (événements Tauri) au lieu du réseau. La fenêtre principale joue le rôle du serveur ; aucun mécanisme supplémentaire à écrire.

---

## 7. Formats de données [P]

| Données | Format | Pourquoi |
| --- | --- | --- |
| Packs | YAML (05) | Écrit par des humains. |
| Sauvegardes, préférences | JSON avec un champ `version` | Écrit par la machine ; versionné pour être migré. |
| Messages de synchro | JSON | Lisible au débogage. |
| Index du store | JSON | Généré par la CI. |

Règle : **YAML pour ce qu'un humain écrit, JSON pour ce que la machine écrit.**

[P] Sessions : chaque session est sauvegardée sous son identifiant (lettres, chiffres et tirets seulement), et la liste des sessions récentes à part. Desktop : `sessions/<id>.json` et `recent.json` dans le dossier de données de l'application. Web : les clés `bombtracker.session.<id>` et `bombtracker.recent` du `localStorage`. L'ancienne sauvegarde unique (`session.json`, `bombtracker.session`) n'est pas reprise : on est en pré-alpha (03 §6.0).

[P] Réglages : `settings.json` dans le dossier de données de l'application (desktop), la clé `bombtracker.settings` (web). JSON versionné : nom dans les rooms, serveur de rooms, et toutes les touches de tous les raccourcis. Une valeur illisible reprend sa valeur standard. Sur le web, l'ancien nom gardé sous `bombtracker.playerName` est repris tant qu'aucun réglage n'a été enregistré.

---

## 8. Store [A]

[A] Avancé avant la 1.0 (retour de RawZ06). Le registre est le dépôt **`Rawz06-Studio/BombTracker-packs`**.

- Un pack = un dossier du registre. Publier = ouvrir une pull request ; modérer = la relire et la fusionner (02 §2.3).
- La CI du registre lance `tracker-cli validate` sur chaque PR, avec tous les packs du registre (ils ne dépendent que les uns des autres), et refuse un pack invalide.
- [P] À la fusion, la CI publie sur **GitHub Pages** du registre :
  - `index.json` : pour chaque pack, son identifiant, nom, auteurs, description, jeu, version, version du tracker demandée, dépendances, capture, et la liste de ses fichiers ;
  - les fichiers de chaque version, sous `packs/<id>/<version>/…`, pour qu'une version publiée ne change plus.
  GitHub Pages autorise les requêtes d'autres sites (CORS), donc la version web peut les lire directement : ni archive à décompresser, ni passage par notre serveur.
- [A] Comme pour les extensions de VS Code en ligne, le **web** garde les packs installés dans le navigateur (**IndexedDB**) ; ils fonctionnent ensuite hors ligne. Le **desktop** les écrit dans `Documents/BombTracker/packs`. Dans les deux cas, l'application vérifie le pack avec le même lecteur avant de l'installer, et refuse un pack invalide.
- [A] Les packs inclus dans l'application (`packs/` du dépôt) restent installés par défaut. Un pack du store ou de l'utilisateur de même identifiant les remplace (§5).
- [A] Le **serveur ne lit toujours pas les packs** : il ne sert ni ne relaie le store.
- [P] Nouveau port `PackSource` côté hôte : `available()` (l'index), `install(id, version)`, `uninstall(id)`. Les règles (dépendances à installer, version compatible, mise à jour disponible) sont dans le moteur, module `store` de `tracker-application`.
- [P] L'adresse de l'index par défaut est fixée au build (`VITE_STORE_URL`, par défaut `https://rawz06-studio.github.io/BombTracker-packs/`), comme celle du serveur de rooms.
- [A] Store non officiel (retour de RawZ06, ticket 7.17) : le réglage *Pack store* (07 §3.8) remplace cette adresse, par exemple pour tester le fork de `BombTracker-packs` de quelqu'un. Vide = le store du build. Le moteur (`tracker-application`, module `settings`, `StoreAddress`) accepte une adresse `https://` (ou `http://` pour un test local) et la ramène au dossier de `index.json`, terminé par `/` ; l'adresse d'un dépôt GitHub (`https://github.com/<owner>/<repo>[/…]`) devient celle de son site GitHub Pages (`https://<owner>.github.io/<repo>/`, propriétaire en minuscules, `.git` retiré ; un dépôt `<owner>.github.io` est servi à la racine). Les packs déjà installés restent : seul l'endroit où l'on télécharge change.
- [P] `tracker index <sortie> <pack>... --with <pack>...` construit le store : il lit chaque pack avec les packs après `--with` (ceux de l'application), refuse un pack avec des erreurs, écrit `index.json` (`format`, puis par pack : `id`, `name`, `version`, `tracker`, `authors`, `description`, `games`, `requires`, `illustration`, `folder`, `files`) et copie les fichiers sous `folder` = `packs/<id>/<version>/`. Le format de `index.json` est dans `tracker-protocol` (module `store`) ; un `format` plus récent que l'application lui demande de se mettre à jour.
- [P] La CI du registre refuse aussi un pack modifié qui garde sa `version` : une version publiée ne change plus.
- [P] Installer : le moteur fait la liste à télécharger (`storePlan` : les packs requis absents ou trop anciens d'abord), l'hôte télécharge chaque fichier depuis GitHub Pages, le moteur relit le pack avec les packs chargés (`checkPack`), puis l'hôte l'écrit. Le desktop écrit d'abord dans `Documents/BombTracker/.store/<id>`, puis déplace le dossier entier dans `packs/` : la surveillance des packs ne voit jamais un pack à moitié écrit. Les fichiers passent un par un en octets (corps brut de la commande Tauri), sans tableau JSON.
- [P] Désinstaller : seulement un pack ajouté par le joueur (un pack livré avec l'application reste). Le moteur ne sait pas oublier un pack chargé : l'application redémarre sur le même écran. Si un pack livré a le même identifiant, il revient.

---

## 9. CI/CD [P]

### Sur chaque PR

- Titre de PR au format Conventional Commits (03 §6.2).
- Rust : `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
- Build WASM.
- TypeScript : vérification des types (`strict`), lint, format.
- Les packs sont validés par la CI du store, plus par celle de l'application.

### À chaque fusion sur `main` (03 §8)

1. Calcul de la version `x.y.build`, mise à jour de `CHANGELOG.md` avec git-cliff, tag.
2. Builds desktop Windows, macOS, Linux (matrice GitHub Actions, action officielle de Tauri), dans les formats ci-dessous.
3. Build de la version web et de l'image Docker du serveur.
4. Release GitHub avec les exécutables et les notes de version ; manifeste de mise à jour signé pour l'updater de Tauri.
5. Déploiement du serveur.

[P] Les builds desktop sont un workflow réutilisable, `.github/workflows/desktop.yml` : la release l'appelle pour son tag et joint les exécutables à la release. Lancé à la main depuis l'onglet *Actions* (*Desktop builds*, *Run workflow*), il construit le commit choisi **sans release, sans tag ni version** : les exécutables, dans un artefact nommé `BombTracker-<version>-test-<commit>-<système>`, restent 14 jours en artefacts du workflow, pour tester une version avant de la publier. Comme la release, il ne part jamais tout seul tant que le dépôt est privé (03 §6.0). macOS : signature locale (`signingIdentity: "-"`), voir ci-dessous.

### Déploiement du serveur [A]

- Image **Docker**, déployée avec **Dokploy**, derrière **Traefik** (HTTPS, nom de domaine).
- Configuration par variables d'environnement uniquement :

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `BIND` | `0.0.0.0:3000` | Adresse d'écoute |
| `ROOM_IDLE_TIMEOUT` | `12h` | Délai sans activité avant suppression d'une room |
| `MAX_ROOMS` | `1000` [P] | Limite anti-abus |
| `WEB_DIR` | aucun [P] | Dossier de la version web à servir à côté de `/ws` ; absent, le serveur ne sert que les rooms |

- [P] Le `Dockerfile` à la racine construit le serveur, le moteur WebAssembly et la version web ; l'image sert la version web (`WEB_DIR=/srv/web`) et les rooms (`/ws`) sur le port 3000, sans droits (utilisateur `nobody`). Le serveur s'arrête tout de suite au `SIGTERM` de `docker stop` : les rooms ne vivent qu'en mémoire, il n'y a rien à enregistrer.
- [A] ~~Publication de l'image~~ : la CI la pousse sur le registre de GitHub (GHCR).
- [P] La CI construit l'image à chaque push, sans la publier, pour garder le `Dockerfile` en état. Chaque release (03 §8) la publie : `ghcr.io/rawz06-studio/bombtracker:<version>` et `:latest`, pour `linux/amd64` seulement (un serveur Dokploy courant ; ARM se fera à la demande). Le cache de build de GitHub Actions sert aux deux.
- [P] Le paquet GHCR hérite de la visibilité du dépôt grâce à l'étiquette `org.opencontainers.image.source` ; s'il est créé privé, RawZ06 le rend public (ou donne un jeton de lecture à Dokploy).
- [P] Déploiement : si le secret `DOKPLOY_DEPLOY_URL` (webhook de déploiement de l'application Dokploy) existe, la release l'appelle après la publication et Dokploy tire la nouvelle image ; sans lui, on déploie à la main depuis Dokploy. Côté Dokploy : application de type image Docker `ghcr.io/rawz06-studio/bombtracker:latest`, port 3000, domaine et HTTPS par Traefik. [A] Domaine de production : `https://bombtracker.rawz06.fr` ; ses rooms sont sur `wss://bombtracker.rawz06.fr/ws`. La version web se connecte au serveur qui la sert ; l'app desktop, servie par Tauri et non par le serveur, reçoit cette adresse au build (`VITE_ROOM_SERVER`, workflow `desktop.yml`), et le champ *Server* des réglages la remplace.

### Formats distribués [A]

| Plateforme | Format | Mise à jour automatique | Remarques |
| --- | --- | --- | --- |
| macOS | **`.dmg` universel** (Apple Silicon et Intel dans un seul fichier) | Oui | On glisse l'app dans Applications. Pas de `.pkg` : demande les droits administrateur et macOS bloque plus durement un `.pkg` non signé. |
| Windows | **`setup.exe` (NSIS)**, installé **pour l'utilisateur courant** | Oui | Pas de droits administrateur, pas de fenêtre UAC. Installe WebView2 s'il manque. |
| Linux | **`.AppImage`** | Oui | Fonctionne sur toutes les distributions ; seul format Linux que l'updater de Tauri met à jour. |
| Linux | **`.deb`** | Non (mise à jour manuelle) | Pour Debian et Ubuntu. |
| Web | Aucun | Toujours à jour | Servie par le serveur. |

[A] Les fichiers portent le **nom du système**, pas celui de l'architecture, et **pas de numéro de version** : `BombTracker-macOS.dmg`, `BombTracker-Windows-setup.exe`, `BombTracker-Linux.AppImage`, `BombTracker-Linux-Debian-Ubuntu.deb`. La version est celle de la release qui les porte. Ainsi les liens `releases/latest/download/<nom>` du README et d'INSTALL.md donnent toujours la dernière version, et la page de release montre chaque fichier une seule fois. `latest.json` pointe vers les fichiers de son tag (`releases/download/<tag>/<nom>`).

Écartés pour l'instant (Could, à la demande des joueurs) : `.exe` portable ou zip Windows (pas de mise à jour automatique, WebView2 non garanti), `.msi`, `.rpm`, Snap, Flatpak.

### Métadonnées des exécutables [A]

Toutes les métadonnées sont renseignées, sur toutes les plateformes, depuis la configuration Tauri (une seule source) :

| Information | Valeur |
| --- | --- |
| Nom du produit | `BombTracker` |
| Éditeur / entreprise | `RawZ06-Studio` |
| Site web | `https://rawz06.fr` |
| Copyright | `© RawZ06-Studio` |
| Version | `x.y.build` (03 §7.1) |
| Description | `Item tracker for randomizers` |
| Identifiant d'application | `fr.rawz06.bombtracker` |

[A] L'application s'appelait RawZTracker jusqu'à la 0.12 et s'appelle **BombTracker** depuis (décision de RawZ06). Pour que les joueurs gardent leurs fichiers, l'app desktop déplace au démarrage l'ancien dossier de données (`fr.rawz06.rawztracker`) et `Documents/RawZTracker` vers leurs nouveaux noms, s'ils n'existent pas encore ; la version web reprend les clés `rawztracker.*` du navigateur sous `bombtracker.*`. Le dépôt GitHub garde son nom tant que RawZ06 ne le renomme pas.

Où elles apparaissent :

| Plateforme | Emplacement |
| --- | --- |
| Windows | Fiche de version de l'`.exe` (propriétés, explorateur, gestionnaire des tâches) ; éditeur et lien d'aide dans *Applications installées* (installeur NSIS). |
| macOS | `Info.plist` de l'app (identifiant, version, copyright), fenêtre *À propos*. |
| Linux | Champs `Maintainer` et `Homepage` du `.deb` ; fichier `.desktop` de l'AppImage. |
| Application | Fenêtre *About* : version, éditeur, lien vers le site. |

L'**identifiant d'application** ne doit **jamais changer** : il détermine le dossier des données de l'utilisateur et la continuité des mises à jour automatiques.

Ces métadonnées sont déclaratives : elles ne remplacent pas une signature et ne changent rien à SmartScreen ni à Gatekeeper.

### Signature des exécutables [A]

**Aucune signature payante, ni avant ni après la 1.0.** Une vraie signature affiche l'identité légale du signataire (nom et prénom pour un particulier), et une auto-signature n'affiche aucun nom : on ne signe donc pas.

| Plateforme | Signature | Ce que voit l'utilisateur au premier lancement |
| --- | --- | --- |
| macOS | Signature locale (*ad hoc*), faite automatiquement par Tauri ; obligatoire pour se lancer sur Apple Silicon. | « Apple n'a pas pu vérifier… » : il autorise l'application une fois dans *Réglages → Confidentialité et sécurité*. |
| Windows | Aucune. | SmartScreen : *Informations complémentaires → Exécuter quand même*. |
| Linux | Aucune (pas nécessaire). | Rien. |

Portée de l'avertissement Windows : SmartScreen ne contrôle que les fichiers **marqués comme téléchargés depuis Internet** par le navigateur (marque *Mark of the Web*). En pratique, il ne s'affiche **qu'une fois, sur l'installeur** téléchargé depuis GitHub. L'application installée et les mises à jour faites par l'updater ne portent pas cette marque et se lancent sans avertissement. Les applications non signées très téléchargées (EmoTracker, par exemple) finissent aussi par acquérir une réputation qui supprime l'avertissement, mais elle est liée à chaque fichier et repart de zéro à chaque version.

[?] À mesurer avec la première release : l'installeur non signé d'OoTR 9.0.0, téléchargé avec la marque *Mark of the Web* et peu diffusé, s'est lancé sans avertissement sur la machine de RawZ06, alors que la vérification SmartScreen des applications et fichiers y est **activée** (réglages par défaut). La réputation ne dépend donc pas seulement de la signature ni du nombre de téléchargements. On vérifiera sur une installation Windows avec les réglages par défaut si notre installeur déclenche SmartScreen ou non.

Un **guide d'installation** en anglais, avec captures d'écran, explique ces étapes pour chaque système (lien depuis le `README.md` et la page de release). [P] Il est à la racine du dépôt, `INSTALL.md` (l'anglais n'a pas sa place dans `docs/`) ; les captures iront dans `assets/install/`. Il dit aussi où sont les données du joueur et comment désinstaller.

### Mises à jour automatiques [A]

- L'application **vérifie au démarrage** si une nouvelle version existe, et propose un menu **« Check for updates »**.
- Si une mise à jour existe, elle affiche la version et les notes de version (tirées du changelog), puis la télécharge et l'installe sur confirmation de l'utilisateur.
- Source : un manifeste `latest.json` publié avec chaque release GitHub (plugin updater de Tauri).
- Le manifeste et les paquets sont **signés avec une clé de mise à jour** gratuite et anonyme, indépendante des certificats ci-dessus : personne ne peut diffuser une fausse mise à jour.
- [A] macOS : une mise à jour installée par l'application elle-même **ne redemande pas** l'autorisation de Gatekeeper. Seul un nouveau téléchargement manuel depuis le navigateur la redemande.
- [P] Mise en œuvre : plugin officiel `tauri-plugin-updater`, appelé par des commandes Rust de `tracker-desktop` (module `update`), sans permission côté JavaScript. Le manifeste est `https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/latest.json`. [P] Une release n'est marquée « latest » qu'après l'envoi de son `latest.json` : avant, pendant la construction des installeurs, les apps installées trouvaient une release sans manifeste et affichaient une erreur.
- [P] Clé de mise à jour : générée par RawZ06 (`pnpm tauri signer generate`). La clé publique est dans `tauri.conf.json` ; la clé privée et son mot de passe sont les secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, sauvegardés hors du dépôt par RawZ06. **Perdre la clé privée coupe les mises à jour automatiques** de toutes les installations existantes.
- [P] La release signe les paquets (`.app.tar.gz` pour macOS, l'installeur NSIS pour Windows, l'AppImage pour Linux), puis le job *Update manifest* écrit `latest.json` (version, notes de la release, signature et adresse du paquet de chaque plateforme) et le joint à la release. Un `.app.tar.gz` universel sert aux deux architectures de Mac.
- [A] Une plateforme manquante ne bloque pas la release (retour de RawZ06) : si un build desktop n'aboutit pas (GitHub n'a parfois pas de machine macOS à donner), *Update manifest* écrit quand même `latest.json` avec les plateformes construites et marque la release « latest ». Relancer les jobs échoués de la release ajoute la plateforme manquante et réécrit `latest.json`.
- [A] L'adresse `releases/latest` ignore les pré-releases : la **dernière release reste une release normale** (pas une pré-release), sinon aucune application ne trouve la mise à jour. Les releases plus anciennes peuvent être passées en pré-release.
- [P] Windows : l'installeur de la mise à jour tourne en mode `passive` (barre de progression, aucune question).
- [P] Tant que le dépôt est **privé**, les fichiers des releases ne sont pas téléchargeables sans compte : la vérification échoue, sans gêner l'application (l'échec au démarrage est seulement journalisé). Les mises à jour automatiques marchent dès que le dépôt est public.
- [?] Windows : à vérifier à l'implémentation. SmartScreen ne contrôle normalement que les fichiers marqués comme venant d'Internet par le navigateur ; un fichier téléchargé par l'updater ne devrait pas l'être.

---

## 10. Dépendances principales [P]

Chaque dépendance est justifiée (03 §5). À confirmer au moment de l'implémentation.

| Besoin | Choix | Pourquoi |
| --- | --- | --- |
| Lecture YAML avec positions | `saphyr` | YAML 1.2 (pas de `no` → `false`), maintenu, donne les positions pour les messages d'erreur. `serde_yaml` n'est plus maintenu. |
| Pont Rust ↔ JS | `wasm-bindgen`, `serde-wasm-bindgen` | Standard de l'écosystème. |
| Types TS générés | `tsify` | S'intègre à `wasm-bindgen`. |
| Schéma JSON des packs | Écrit à la main (`schemas/`) | Le lecteur de packs n'utilise pas serde (il garde les positions), il n'y a donc pas de structures d'où générer le schéma. Un test (`jsonschema`, en dépendance de test) vérifie que les packs officiels le respectent. `schemars` n'est pas utilisé. |
| Application desktop | `tauri` 2 | Décision 02 §3. |
| Surveillance des fichiers | `notify` | Standard, multiplateforme. |
| Serveur | `axum`, `tokio` | Repris du PoC, éprouvés. |
| Bundler web | Vite | Rapide, configuration minimale. |
| Styles de l'interface | Tailwind CSS v4 (`tailwindcss`, `@tailwindcss/vite`) | [A] Design system par jetons, retour de RawZ06 (07 §6). Hors rendu du tracker. |
| Dialogues natifs (desktop) | `tauri-plugin-dialog` | [A] Plugin officiel de Tauri : confirmations et messages natifs (07 §5). |

[A] `tsify` et `schemars` apportent des macros `derive` hors de la liste de 03 §3. Elles sont **autorisées dans les adaptateurs** (`pack`, `wasm`), à condition de respecter les règles du projet : jamais dans le domaine ni les cas d'usage, et uniquement sur des structures de données simples (DTO).

---

## 11. Tests par couche [P]

| Couche | Tests |
| --- | --- |
| `domain`, `application` | Unitaires : état de départ + commandes → état attendu. |
| `pack` | Packs d'exemple valides, et packs invalides dont on vérifie le **message d'erreur exact** (fichier, ligne, suggestion). |
| `view` | Arbre de vue attendu pour un layout et un état donnés. |
| `protocol`, `server` | Intégration : plusieurs clients dans une room, ordre des révisions, reconnexion. |
| Renderer | Quelques tests de bout en bout dans un navigateur (Should). |
| Packs officiels | Validés par la CI du store ; une copie figée de `oot` sert aux tests du moteur et des schémas. |

---

## 12. Questions ouvertes

1. ~~Persistance des rooms~~ : en mémoire (§6.3).
2. ~~Durée de vie~~ : `ROOM_IDLE_TIMEOUT`, 12 h par défaut (§6.3).
3. ~~Hébergement~~ : Docker, Dokploy, Traefik (§9).
4. ~~Signature~~ : aucune signature payante, signature locale sur macOS, guide d'installation (§9).
5. ~~Macros `tsify` / `schemars`~~ : autorisées dans les adaptateurs (§10).
6. ~~Signature Windows~~ : abandonnée. Sans réputation SmartScreen, une application signée affiche le même avertissement ; seul le nom légal de l'éditeur remplace « Éditeur inconnu ».
