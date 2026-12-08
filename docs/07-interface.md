# BombTracker — 07. Interface

> Les écrans de l'application et leur comportement.
> Le **contenu** du tracker (items, hints, mise en page) vient entièrement des packs (05). Ce document décrit **tout le reste** : l'interface de l'application autour des layouts.
> Légende : **[A]** = décidé par RawZ06, **[P]** = proposition à valider, **[?]** = question ouverte.

---

## 1. Principes [P]

1. **Le tracker d'abord.** Pendant une partie, l'écran ne montre que les layouts. L'interface de l'application (barres, boutons) est cachée par défaut et n'apparaît qu'à la demande.
2. **Prêt pour la capture.** Une fenêtre de tracker doit pouvoir être capturée telle quelle par OBS, sans rien à recadrer.
3. **Clavier et souris.** Tout ce qui se fait pendant une partie (hints, annuler, menus) est faisable au clavier, sans lâcher la manette trop longtemps.
4. **Pas d'action destructrice sans confirmation** : reset, quitter une room, supprimer un preset.
5. **Interface en anglais** (02 §5) ; les textes sont regroupés pour pouvoir être traduits plus tard.
6. **Même interface** sur le desktop, la version web et OBS (02 §3).

---

## 2. Parcours principaux

| Parcours | Étapes |
| --- | --- |
| Jouer seul | Accueil → choisir un preset (ou composer) → tracker |
| Reprendre une partie | Accueil → session récente → tracker, dans l'état où on l'a laissé |
| Tracker à plusieurs | Accueil → *Create room* (preset ou composition, nom, mot de passe facultatif) ou *Join room* (nom d'une room ouverte) → tracker partagé |
| Afficher son tracker dans OBS | Capture de la fenêtre, ou lien de la room en source navigateur |
| Créer un layout | Écrire le YAML dans son éditeur → le tracker se recharge à chaque sauvegarde |

### Adresses et retour en arrière [P]

[A] Chaque endroit de l'application a sa propre adresse, sans `#`, qui dit ce qu'on regarde : la recharger, la remettre en favori ou la partager rouvre le même endroit.

| Adresse | Endroit |
| --- | --- |
| `/` | Accueil |
| `/new` | Composition (§3.2) |
| `/settings` | Réglages (§3.8) |
| `/packs` | Packs (§3.9) |
| `/tracker/<session>` | Tracker d'une session seule, par l'identifiant de sa sauvegarde |
| `/room/<nom>` | Tracker d'une session dans une room : c'est le **lien de la room** (§3.6) |

- [P] L'adresse d'une session est celle de sa sauvegarde locale : elle rouvre la session sur cet appareil, pas sur un autre. Une session qui n'est plus sauvegardée (oubliée, autre navigateur) mène à l'accueil.
- [P] Quand la session rejoint une room, l'adresse devient `/room/<nom>` ; quand elle la quitte, elle redevient `/tracker/<session>`. L'adresse affichée est donc toujours le lien à copier, et celui à mettre comme source navigateur dans OBS (§3.7).
- [P] Ouvrir `/room/<nom>` rouvre la session récente déjà partagée dans cette room s'il y en a une, sinon une nouvelle session ; puis la fenêtre *Join room* pré-remplie : on ne rejoint jamais une room sans le demander. Les anciens liens `/?room=<nom>` mènent au même endroit.
- [P] Une adresse inconnue, `/tracker` ou `/room` sans nom, mène à l'accueil. Le serveur répond aux adresses du tableau avec l'application ; un autre fichier absent reste une erreur 404.
- Chaque endroit affiché est une entrée de l'historique du navigateur : Précédent et Suivant, du navigateur ou de la souris, passent de l'un à l'autre, comme le bouton *← Back* des écrans.
- Quitter le tracker ainsi termine la session comme le bouton *Home* : elle est enregistrée dans les sessions récentes, et dans une room il faut confirmer. Si le joueur reste, l'adresse revient sur le tracker.
- [P] Suivant vers un tracker quitté rouvre sa session sauvegardée, comme les sessions récentes.

---

## 3. Écrans

### 3.1 Accueil [P]

```
┌──────────────────────────────────────────────────────────────┐
│  BombTracker                                   ⚙  ⟳ 0.4.37   │
├──────────────────────────────────────────────────────────────┤
│  Recent sessions                                             │
│   ▸ Keysanity — oot                   2 hours ago            │
│   ▸ OoTxMM shared — room "zelda-cup"  yesterday              │
│                                                              │
│  Online sessions                                             │
│   ▸ zelda-cup        Standard           ● 3                  │
│   ▸ 🔒 weekly-42      Keysanity          ● 5                  │
│  Presets                                                     │
│   [ Standard ]  [ Keysanity ]  [ Hints ]  [ OoTxMM ]         │
│                                                              │
│  [ + New tracker ] [ + Create room ] [ ⇄ Join room ] [ ▦ Packs ] │
└──────────────────────────────────────────────────────────────┘
```

- [A] L'application **s'ouvre sur l'accueil**. Dans le navigateur, son adresse (`/settings`, `/tracker/<session>`, `/room/<nom>`…) rouvre cet endroit (§2).
- **Sessions récentes** : une session = une composition + son état. Un clic la rouvre telle quelle.
- **Presets** : ceux des packs installés et ceux enregistrés par l'utilisateur. [A] Les packs officiels offrent *OoT 64* seul, *OoT 64 + Keysanity + Hints*, et chaque compact seul (*Compact*, *Compact Franco*, *Compact RSL*, *Compact Rupees of Time*). *(Retour de RawZ06.)*
- **New tracker** ouvre l'écran de composition (§3.2).
- ⚙ ouvre les réglages (§3.8), ⟳ indique la version et signale une mise à jour disponible.
- [P] Une session récente garde son titre, sa room éventuelle et l'heure de sa dernière sauvegarde. Titre : le nom du preset dont elle montre exactement les layouts, sinon les noms de ses layouts joints par « + ». La liste garde les **10** dernières sessions, la plus récente en haut ; au-delà, la plus ancienne est oubliée et sa sauvegarde supprimée. ✕ retire une session de la liste. Ces règles sont dans le moteur (`tracker-application`, module `recent`).
- [P] Rouvrir une session partagée rouvre son état local, puis propose de rejoindre sa room (la fenêtre *Join room*, pré-remplie) : on ne rejoint jamais une room sans le demander.
- [P] Chaque preset est une carte, avec l'`illustration` de son pack en fond (05 §3) ; la grille de cartes s'adapte à la largeur de la fenêtre.
- [P] Un clic sur un preset ouvre une **nouvelle** session (tous les items à leur départ), même si une session récente montre déjà ce preset.
- [A] **Create room** et **Join room** sont deux actions distinctes *(retour de RawZ06 : on les confondait)*. *Create room* demande d'abord ce que la room partage : un preset, ou une composition libre (§3.2) ; puis la fenêtre *Create room* (nom, ⚄ nom au hasard, mot de passe **facultatif**, nom affiché). Elle est refusée si une room de ce nom est déjà ouverte. *Join room* ouvre directement la fenêtre *Join room* (nom, mot de passe si la room en a un, nom affiché) : la composition de la room remplace la sienne ; refusée si aucune room de ce nom n'est ouverte. Revenir dans la room d'une session (*Join again*, session récente, petite fenêtre de `Ctrl+L`) la recrée si le serveur l'a perdue.
- [A] **Online sessions** : une section à part, sous les sessions récentes (qui restent locales), liste les **rooms ouvertes** sur le serveur (06 §6.3) : nom, titre de la composition, nombre de participants, 🔒 si elle a un mot de passe. Un clic ouvre la fenêtre *Join room* pré-remplie. [P] La liste se charge à l'ouverture de l'accueil, avec un bouton pour la rafraîchir ; hors ligne, la section dit que le serveur est injoignable.
- [P] ⌂ dans la barre d'outils et `Ctrl+H` ramènent à l'accueil après avoir sauvegardé ; dans une room, on confirme d'abord, car on la quitte.
- [A] Rejoindre une room (bouton *Join room*, clic sur une room ouverte, lien de room `/room/<nom>`) affiche d'abord la fenêtre *Join room* **par-dessus l'écran en cours**, sans tracker derrière ; le tracker s'ouvre une fois la room rejointe, et *Cancel* laisse l'écran tel quel. Un lien de room dont la session est déjà dans les sessions récentes rouvre cette session. *(Retour de RawZ06 : un tracker en fond derrière la fenêtre était incohérent.)*
- [A] Le **logo** en haut à gauche de chaque écran (accueil, composition, réglages, packs) ramène à l'accueil. *(Retour de RawZ06.)*

### 3.2 Composition [P]

Choisir les layouts d'une nouvelle session.

```
┌──────────────────────────────────────────────────────────────┐
│  New tracker                                                 │
├──────────────────────────────────────────────────────────────┤
│  Start from preset: [ Keysanity ▾ ]                          │
│                                                              │
│  Layouts                                                     │
│   oot-standard   ☑ Compact   ☑ Keys   ☐ Hints   ☐ Songs      │
│   mm-standard    ☐ Compact   ☐ Masks                         │
│                                                              │
│  Settings (Should)        Shared items (Should)              │
│   ☑ Keysanity              ☐ oot/hookshot = mm/hookshot      │
│   MQ dungeons: [ 0 ]                                         │
│                                                              │
│                          [ Save as preset ]   [ Start ▸ ]    │
└──────────────────────────────────────────────────────────────┘
```

- La disposition initiale vient du preset ; sinon les layouts sont placés côte à côte, et on l'ajuste ensuite dans le tracker (§3.4).
- [P] À l'ouverture, le premier preset est choisi et ses layouts cochés. Choisir un preset coche exactement ses layouts ; *None* garde les cases telles quelles.
- [P] Les layouts cochés gardent la place que le preset leur donne ; ceux qu'on décoche quittent la disposition, ceux qu'on coche en plus s'ajoutent côte à côte, dans l'ordre de l'écran. Un layout que le preset masque est affiché s'il est coché. Cette règle est dans le moteur (`tracker-application`, module `compose`).
- [P] *Start* et *Save as preset* demandent au moins un layout coché. *Save as preset* écrit le fichier de preset de ces choix, comme depuis le tracker (§3.3). *← Back* revient à l'accueil.
- [P] Les blocs *Settings* et *Shared items* (Should, B-C7, B-C9) attendent leurs tickets : l'écran ne montre pour l'instant que le preset et les layouts.

### 3.3 Tracker [P]

L'écran principal. Par défaut, **il n'affiche que les layouts**.

```
┌──────────────────────────────────────┬───────────────────────┐
│                                      │                       │
│            compact                   │        keys           │
│                                      │                       │
│                                      ├───────────────────────┤
│                                      │        hints          │
│                                      │                       │
└──────────────────────────────────────┴───────────────────────┘
```

**Barre d'outils**, affichée au survol du haut de la fenêtre ou avec `Esc`. [A] Le réglage *Show the toolbar on hover* (section *General*, activé par défaut) permet de ne l'afficher qu'avec `Esc`. *(Retour de RawZ06.)*

```
┌──────────────────────────────────────────────────────────────┐
│ ⌂  ↶ ↷  ▦ Layouts ▾  ✥ Arrange  ⇄ Room: zelda-cup ● 3  🔍 x1 ▾  ⋯ │
└──────────────────────────────────────────────────────────────┘
```

| Élément | Rôle |
| --- | --- |
| ⌂ | Retour à l'accueil (la session est sauvegardée). |
| ↶ ↷ | Annuler / rétablir. |
| ▦ Layouts | Afficher / masquer chaque layout, en ajouter ou en retirer. |
| ✥ Arrange | Mode disposition (§3.4). |
| ⇄ Room | État de la room (§3.6). |
| 🔍 Zoom | [A] x1 (par défaut), x1.5, x2 : agrandit tout le tracker, et la fenêtre avec (§5). [P] Gardé avec la session ; propre à chacun dans une room (04 §8). |
| ⋯ | Reset, enregistrer comme preset, fenêtre toujours au premier plan, détacher un layout (Should). |

**Comportement des items** : celui défini par le layout (04 §3.4 ; clic gauche avance, clic droit recule, clic milieu change la marque, molette pour les compteurs et les marques, jamais pour allumer ou éteindre ; le label d'une marque réagit comme l'item).

- [A] **Petite fenêtre** (`Ctrl+L`, navigateur seulement) : le tracker passe dans une fenêtre popup du navigateur, sans barres, à la taille du tracker. Elle reprend la session et sa room, sans redemander le mot de passe (il passe par le stockage de session du navigateur, jamais sur le disque) ; l'onglet revient à l'accueil et quitte la room. Sur le desktop, la fenêtre est déjà à la taille du tracker : le raccourci ne fait rien. *(Retour de RawZ06.)*

### 3.4 Mode disposition [P]

Activé par *Arrange* ou `Ctrl+E`. Le tracker reste visible, avec en surimpression :

- un cadre et le nom de chaque layout ;
- une **poignée** pour glisser un layout vers une autre zone : en le lâchant sur le bord gauche, droit, haut ou bas d'une zone, on la coupe en deux (comme le docking d'un éditeur de code) ;
- un bouton pour masquer chaque layout.

`Esc` ou *Done* quitte le mode. La disposition est enregistrée avec la session (et partagée dans une room, 04 §8).

### 3.5 Saisie des hints [A]

*(Retour de RawZ06 avant la 1.0 : beaucoup de joueurs tenaient leurs hints dans un tableur. La saisie se fait donc **comme dans un tableur** : une case = une entrée. Remplace la fenêtre de saisie.)*

Chaque liste de hints est un **tableau** : une ligne par hint, une colonne par champ du type (05 §4.1). [P] Une liste par type, comme aujourd'hui (WotH, Barren, Path, Always, Sometimes, Dual, notes).

```
 Sometimes ─────────────────┬──────────────┬──────────────
 Location                   │ Item         │ Note
 Anju's Chickens            │ Bow          │
 anju█                      │              │
   ▸ Anju's Chickens        │              │
     Anju's Mask            │              │
```

- [A] Un clic sur une case l'ouvre en saisie, pour que la souris marche aussi bien que le clavier ; les flèches la sélectionnent ; **taper écrit directement dedans**, sans fenêtre. Cliquer ailleurs garde ce qui est écrit, comme un tableur. *(Retour de RawZ06 : avant, un clic ailleurs refermait la case sans rien garder.)*
- [A] **Autocomplétion** au fil de la frappe dans la liste du champ (zones, objectifs, emplacements, items) : `↑` `↓` pour choisir, `Tab` ou `Entrée` pour valider. [A] **Pas d'autocomplétion** dans une case explicitement libre (champ `text`, notes, type `free`).
- [P] Comme dans un tableur : `Tab` passe à la case de droite, `Entrée` à la ligne du dessous, `Suppr` vide la case, `Esc` annule la saisie en cours, `F2` modifie le contenu sans l'effacer.
- [A] L'autocomplétion est **une aide, pas une contrainte** : une case de liste accepte aussi un texte libre. La liste propose alors en dernier « “texte” (free text) » ; `Entrée` prend la première suggestion seulement si son nom commence par le texte tapé, sinon le texte tel quel. Une case remplie en texte libre est mise en évidence (italique, trait bleu à gauche). *(Retour de RawZ06.)*
- **Always** : la colonne emplacement est remplie par le layout et ne se modifie pas.
- **Dual** : deux paires de colonnes emplacement / item.
- [P] Une liste qui accepte plusieurs types (`kinds: [sometimes, dual, item, free]`) a une première colonne *Type*, choisie dans une liste déroulante et non tapée ; les colonnes suivantes suivent les champs du type de la ligne, l'en-tête ceux du premier type.
- Clic droit sur une ligne remplie : la marquer comme traitée (barrée), ou ne plus l'être.

### 3.6 Rooms [P]

**Rejoindre** (*Join room* depuis l'accueil ou la barre d'outils ; *Create room* est la même fenêtre, titrée *Create room*, avec ⚄ et « Password (optional) ») :

```
┌─ Join room ────────────────────────────┐
│ Room name  [ zelda-cup             ]   │
│            [ ⚄ Random name ]           │
│ Password   [ ••••••                ]   │
│ Your name  [ RawZ06                ]   │
│                                        │
│ ⓘ Everyone in the room shares items,   │
│   hints and layouts.                   │
│                                        │
│               [ Cancel ]  [ Join ▸ ]   │
└────────────────────────────────────────┘
```

- Si la room n'existe pas, elle est créée avec la session en cours ; le mot de passe saisi devient celui de la room (vide = pas de mot de passe).
- Si elle a un mot de passe et qu'il est faux : message « Wrong password », la saisie reste ouverte.
- Le **nom affiché** est pré-rempli avec celui des réglages.
- [A] Si elle existe, la session locale est **remplacée** par celle de la room, après confirmation.
- Pack manquant : message clair (« This room needs oot-standard 1.2 ») ; avec le store (Should), bouton pour l'installer.
- [P] Choix faits pour la première version (M5), à confirmer par RawZ06 :
  - la confirmation est le bouton *Join* lui-même : la fenêtre prévient que l'état de la room remplace le sien s'il existe ;
  - le lien de la room est `https://<serveur>/room/<nom>`, l'adresse du tracker pendant la partie (§2) ; l'ouvrir affiche cette fenêtre avec le nom rempli ;
  - le nom affiché est retenu dans le navigateur (`localStorage`) en attendant les réglages (M6) ;
  - un nom aléatoire est de la forme `golden-ocarina-42` ;
  - adresse du serveur : la version web parle au serveur qui l'a servie (`/ws`), `pnpm dev` relaie `/ws` vers `localhost:3000`, l'application de bureau utilise `ws://localhost:3000/ws` (ou `VITE_ROOM_SERVER` à la compilation) en attendant l'adresse officielle ([?] nom de domaine) et le réglage (§3.8).

**Pendant la partie**, l'indicateur de la barre d'outils montre :

| Indicateur | Sens |
| --- | --- |
| ● vert + nombre | Connecté, nombre de participants ; au survol, leurs noms |
| ● orange | Reconnexion en cours (les changements continuent localement) |
| ● rouge | Déconnecté ; bouton pour réessayer |

Menu de la room : liste des participants, copier le **lien de la room** (sans le mot de passe), quitter la room.

### 3.7 Affichage pour OBS [P]

- [A] **Pas de vue en lecture seule** : le streamer affiche son tracker et l'édite lui-même. Il capture sa fenêtre, ou ajoute le lien de la room comme source navigateur dans OBS.
- La barre d'outils étant cachée par défaut (§3.3), la capture ne montre que les layouts.
- Fond : celui du thème ; [Should] fond transparent ou couleur de chroma (02, B-R4).
- Desktop (Should) : détacher un layout dans sa propre fenêtre, sans bordure, pour une capture de fenêtre.

### 3.8 Réglages [P]

| Section | Contenu |
| --- | --- |
| General | Langue (English seulement en v1), fenêtre toujours au premier plan. |
| Shortcuts | Liste des raccourcis, modifiables. |
| Sound | Activer / désactiver, volume (Should). |
| Packs | Store des packs (officiel ou non), dossier des packs, ouvrir le dossier, recharger. |
| Online | Adresse du serveur (pour un serveur auto-hébergé), nom affiché dans les rooms. |
| Updates | Vérifier au démarrage, *Check for updates*. |

- [P] L'écran s'ouvre par ⚙ sur l'accueil et revient à l'accueil par *← Back*. Chaque changement est gardé aussitôt, sans bouton *Save*.
- [P] Chaque section arrive avec le ticket qui la rend utile : *General* (langue, English seulement) ; *Online* et *Shortcuts* dès le ticket 6.3 ; *Packs* avec l'écran des packs (6.4) ; *Always on top* avec la fenêtre desktop (6.5) ; *Updates* avec la mise à jour (6.7). *Sound* (Should) attend qu'il y ait des sons.
- [P] *Room server* : vide = le serveur officiel (affiché en grisé) ; sinon une adresse `ws://` ou `wss://`. Une adresse refusée n'est pas gardée, et l'écran dit pourquoi. Le nom affiché dans les rooms fait au plus 32 caractères ; la fenêtre *Join room* le reprend et le garde.
- [A] *Pack store* (retour de RawZ06, ticket 7.17) : vide = le store officiel (affiché en grisé) ; sinon l'adresse d'un store ou d'un dépôt GitHub (un fork de `BombTracker-packs`), que le moteur traduit en adresse GitHub Pages et que le champ affiche ainsi. Une adresse refusée n'est pas gardée, et l'écran dit pourquoi. *Use official* (visible seulement avec un store non officiel) vide le champ et revient au store officiel (06 §8).
- [P] *Shortcuts* : *Change* attend la touche suivante, qui remplace toutes les touches du raccourci. Une touche déjà prise par un autre raccourci est refusée avec son nom ; une touche de modification seule (Shift, Ctrl…) est ignorée. Un clic sur *Change* pendant l'attente annule. *Reset all shortcuts* (avec confirmation) remet les touches du §4. Ces règles sont dans le moteur (`tracker-application`, modules `shortcuts` et `settings`).

### 3.9 Packs [P]

- Liste des packs installés : nom, version, auteur, état (OK, erreurs, mise à jour disponible avec le store).
- *Open packs folder* : ouvre le dossier dans l'explorateur de fichiers, pour ajouter un pack à la main.
- Onglet **Store** : parcourir, installer, mettre à jour, désinstaller (06 §8). [A] Avancé avant la 1.0 (retour de RawZ06). Chaque pack du store est une carte : nom, auteur, jeu, version, description, capture, dépendances ; bouton *Install*, ou *Update* si une version plus récente existe, ou *Installed*. Installer un pack installe aussi les packs dont il dépend. Les packs livrés avec l'application (aucun depuis que `oot` et `oot-compact` sont dans le store) ne se désinstallent pas ; un pack du store du même identifiant les remplace.
- [A] Store non officiel (ticket 7.17) : quand les packs ne viennent pas du store officiel (réglage *Pack store*, ou build avec un autre `VITE_STORE_URL`), l'onglet *Store* montre sous son titre un bandeau discret ⚠ *Unofficial store* avec l'adresse utilisée et un bouton *Settings*. Il ne bloque rien : parcourir et installer marchent comme avec le store officiel.
- [P] L'écran s'ouvre par *▦ Packs* sur l'accueil. Chaque pack est une carte : nom, version, auteurs, description, badge *official* (livré avec l'application, ou servi par le serveur sur le web) ou *user* (ajouté par le joueur), et état de sa dernière lecture : *OK*, des avertissements, ou des erreurs. Avec des erreurs, la carte dit si la dernière version valide reste utilisée ou si le pack n'est pas chargé ; un clic déplie les messages (§3.10).
- [P] *⟳ Reload packs* relit tous les packs, y compris ceux ajoutés à la main. *Open packs folder* (desktop seulement) ouvre `Documents/BombTracker/packs` dans le gestionnaire de fichiers du système, sans nouvelle dépendance. La version web n'a pas de dossier de packs.
- [P] L'écran se met à jour tout seul quand un fichier de pack change.
- [P] La section *Packs* des réglages (§3.8) montre le dossier des packs, *Open packs folder* et *⟳ Reload packs*.

### 3.10 Erreurs de pack [P]

Pour les auteurs de layouts, pendant le rechargement à chaud (06 §5) :

```
┌─ oot-standard: 2 errors ─────────────────────────────── ✕ ┐
│ ✖ layouts/compact.yaml:4:38  unknown item "hookshoot"     │
│                              did you mean "hookshot"?     │
│ ✖ games/oot/items.yaml:12:5  unknown key "stpes"          │
│                              did you mean "steps"?        │
│ The last valid version is still displayed.                │
└───────────────────────────────────────────────────────────┘
```

Le panneau disparaît dès que le pack redevient valide. Les avertissements sont dans un panneau repliable séparé. [A] Erreurs comme avertissements se **masquent** (*Hide*) : il ne reste qu'un petit badge « ⚠ n » dans le coin, qui les réaffiche d'un clic ; de nouveaux problèmes rouvrent le panneau. *(Retour de RawZ06 : le panneau des avertissements cachait le bas du tracker.)*

### 3.11 Mise à jour de l'application [P]

```
┌─ Update available ─────────────────────┐
│ BombTracker 0.5.42 (you have 0.4.37)   │
│                                        │
│ Features                               │
│  • Add dual hints                      │
│ Fixes                                  │
│  • Keep hints after a room reset       │
│                                        │
│        [ Later ]  [ Install & restart ]│
└────────────────────────────────────────┘
```

- [P] Au démarrage, si *Check at startup* est coché (par défaut), le desktop cherche une version plus récente ; s'il en trouve une, la fenêtre s'ouvre, et la version s'affiche sur l'accueil à côté de la version actuelle (⟳ 0.5.42) pour la rouvrir après *Later*. Hors ligne, rien ne s'affiche.
- [P] Les notes reprennent les sections de la release (*Features*, *Fixes*…) et leurs lignes ; le reste (titre, liens) est laissé de côté.
- [P] *Install & restart* sauvegarde la session, télécharge, installe et relance l'application. En cas d'échec, la fenêtre affiche la raison et propose *Try again*.
- [P] Réglages, section *Updates* (desktop seulement) : *Check at startup*, *Check for updates* et le résultat (« You have the latest version », la fenêtre de mise à jour, ou l'erreur). La version web est toujours à jour et n'a pas cette section.

---

## 4. Raccourcis clavier par défaut [P]

| Raccourci | Action |
| --- | --- |
| `Esc` | Afficher / masquer la barre d'outils ; fermer une fenêtre de saisie |
| `Ctrl+Z` | Annuler |
| `Ctrl+Shift+Z` / `Ctrl+Y` | Rétablir |
| `Ctrl+E` | Mode disposition |
| `Ctrl+Shift+R` | Reset (avec confirmation) |
| `Ctrl+J` | Rejoindre une room |
| `Ctrl+H` | Retour à l'accueil |
| `Ctrl+L` | Navigateur : le tracker passe dans une petite fenêtre (§3.3) |

Sur macOS, `Cmd` remplace `Ctrl`. Toutes ces touches se changent dans les réglages (§3.8).

---

## 5. Fenêtre (desktop) [P]

- Position et zoom **mémorisés par session**.
- Option **toujours au premier plan** (pratique quand le jeu tourne sur le même écran).
- [A] La fenêtre prend **la taille du tracker** (sa taille de définition × le zoom, 05 §6.5), et la suit quand on ajoute, masque ou déplace un layout, ou qu'on change le zoom. Le contenu ne se redimensionne plus avec la fenêtre.
- [A] Disposition : plus de séparateurs à glisser (§3.4). Chaque zone a la taille de ses layouts collés les uns aux autres, et la fenêtre la somme des zones.
- [P] Chaque session récente garde la place de la fenêtre et son zoom à sa dernière sauvegarde ; la rouvrir remet la fenêtre ainsi. Une nouvelle session garde la place de la fenêtre, au zoom x1.
- [P] L'application rouvre aussi la fenêtre là où elle était au dernier lancement (gardé dans les réglages). Une place dont le haut de la fenêtre ne tombe sur aucun écran (écran débranché) n'est pas reprise : la fenêtre est centrée, avec sa taille.
- [A] Quand la fenêtre change de taille (retour à l'accueil depuis un petit tracker, layout qui grandit), elle revient **entière dans l'écran** où elle est le plus, dans sa zone utile (sans la barre des tâches) : un tracker de 300 px au milieu de l'écran ne rend pas un accueil qui déborde. *(Retour de RawZ06.)*
- [A] L'accueil et le tracker ont **chacun leur place**, retenue dans les réglages : le dernier endroit où le joueur a mis la fenêtre de l'accueil, et celui où il a mis un tracker. Un tracker s'ouvre à la place de sa session (session récente), sinon à la dernière place d'un tracker, sinon au **milieu** de la fenêtre de l'accueil (elle rétrécit autour de son milieu). Revenir à l'accueil remet sa fenêtre où elle était, à sa taille. *(Retour de RawZ06.)*
- [P] Taille de la première ouverture : 960×680, pour que l'accueil soit lisible ; les écrans autres que le tracker (accueil, composition, réglages) gardent une fenêtre libre, le minimum reste 200×150.
- [P] *Always on top* est dans les réglages, section *General* (§3.8), desktop seulement : le navigateur ne laisse pas une page passer au premier plan.
- [P] La fenêtre est pilotée par des commandes de l'application desktop (`tracker-desktop`, module `window`), sans permission Tauri supplémentaire.

---

### Fenêtres de dialogue sur le desktop [A]

*(Retour de RawZ06 : sur le desktop, rien ne doit se dessiner par-dessus la page comme dans un navigateur.)*

- [A] Les **confirmations** (quitter une room, reset, quitter la page…) et les **messages** sont des boîtes de dialogue **natives** du système, par le plugin officiel `tauri-plugin-dialog`, et non `window.confirm` ou `window.alert`.
- [A] Les **fenêtres** *Create room*, *Join room*, le choix du preset d'une room et la *mise à jour* s'ouvrent dans une **vraie fenêtre** de l'application, modale, centrée sur la fenêtre principale, à sa taille propre. La fenêtre principale attend la réponse.
- [P] Le **nom d'un preset** (*Save as preset…*) se demande aussi dans une vraie fenêtre : le plugin n'a pas de question à une ligne, et la webview de macOS ignore `window.prompt`.
- [P] Une seule fenêtre de dialogue à la fois (`dialog`). Elle ne fait qu'afficher le formulaire : la fenêtre principale garde la logique (rejoindre, installer) et lui répond par des événements Tauri (refus du serveur, échec du téléchargement). Fermer la fenêtre par sa barre de titre vaut *Cancel*.
- [P] Le web garde des fenêtres dessinées dans la page (`<dialog>`) : le navigateur ne sait pas ouvrir une fenêtre modale. Le code de l'application demande « confirmer », « ouvrir la fenêtre Join room » à l'hôte (`host.ts`), qui choisit la manière selon la plateforme.

---

## 6. Identité visuelle de l'application [P]

- Interface de l'application **sobre et sombre**, pour ne pas concurrencer les layouts.
- Les couleurs, polices et icônes de l'interface sont définies une fois (jetons de design), séparément des thèmes de packs.
- [A] **Design system** *(retour de RawZ06 : l'interface hors tracker manquait de cohérence, le survol notamment)* :
  - [A] **Tailwind CSS v4**, configuré par des jetons (`@theme`) : couleurs, espacements, rayons, ombres, typographie. Aucune couleur ni taille écrite en dur dans un écran.
  - [P] Couleurs tirées du logo : bleu marine `#14254A` et ses nuances pour les fonds et l'accent, blanc cassé pour le texte, plus une couleur de succès, d'avertissement et d'erreur.
  - [P] **Composants communs**, seuls à porter des styles : bouton (principal, secondaire, discret, danger), champ, case à cocher, sélecteur, carte, fenêtre, menu, badge, onglet, message. Chacun a les mêmes états : survol, focus visible au clavier, appui, désactivé.
  - [P] Survol **discret et uniforme** : un léger éclaircissement du fond et une transition courte, jamais un changement de bordure de couleur vive.
  - [A] Le **rendu du tracker** (layouts, items, hints) n'utilise pas ce design system : il suit les thèmes des packs. La barre d'outils et les fenêtres, si.
  - [P] Une maquette de l'accueil est validée par RawZ06 avant de refaire les autres écrans.
- [A] On garde **l'esprit** de l'accueil du PoC (artworks, badges *official* / *update*), mais **refait proprement** : une mise en page **responsive** qui s'adapte à la taille de la fenêtre, à la place de la grille fixe du PoC.

---

## 7. Questions ouvertes

1. ~~Au lancement~~ : l'accueil, avec toutes les informations.
2. ~~Nom affiché dans les rooms~~ : oui (§3.6).
3. ~~Lecture seule pour OBS~~ : non, le streamer édite lui-même (§3.7).
4. ~~Identité visuelle~~ : l'esprit du PoC, redessiné et responsive (§6).
5. ~~Rejoindre une room existante~~ : remplace la session locale après confirmation (§3.6).
6. Mot de passe des rooms : ajouté (§3.6).
