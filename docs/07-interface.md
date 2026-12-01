# RawZTracker — 07. Interface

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
| Tracker à plusieurs | Accueil → *Join room* → nom de la room → tracker partagé |
| Afficher une room dans OBS | Copier le lien d'affichage de la room → source navigateur OBS |
| Créer un layout | Écrire le YAML dans son éditeur → le tracker se recharge à chaque sauvegarde |

---

## 3. Écrans

### 3.1 Accueil [P]

```
┌──────────────────────────────────────────────────────────────┐
│  RawZTracker                                   ⚙  ⟳ 0.4.37   │
├──────────────────────────────────────────────────────────────┤
│  Recent sessions                                             │
│   ▸ Keysanity — oot-standard          2 hours ago            │
│   ▸ OoTxMM shared — room "zelda-cup"  yesterday              │
│                                                              │
│  Presets                                                     │
│   [ Standard ]  [ Keysanity ]  [ Hints ]  [ OoTxMM ]         │
│                                                              │
│  [ + New tracker ]    [ ⇄ Join room ]    [ ▦ Packs ]         │
└──────────────────────────────────────────────────────────────┘
```

- **Sessions récentes** : une session = une composition + son état. Un clic la rouvre telle quelle.
- **Presets** : ceux des packs installés et ceux enregistrés par l'utilisateur.
- **New tracker** ouvre l'écran de composition (§3.2).
- ⚙ ouvre les réglages (§3.8), ⟳ indique la version et signale une mise à jour disponible.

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

**Barre d'outils**, affichée au survol du haut de la fenêtre ou avec `Esc` :

```
┌──────────────────────────────────────────────────────────────┐
│ ⌂  ↶ ↷  ▦ Layouts ▾  ✥ Arrange  ⇄ Room: zelda-cup ● 3   ⋯    │
└──────────────────────────────────────────────────────────────┘
```

| Élément | Rôle |
| --- | --- |
| ⌂ | Retour à l'accueil (la session est sauvegardée). |
| ↶ ↷ | Annuler / rétablir. |
| ▦ Layouts | Afficher / masquer chaque layout, en ajouter ou en retirer. |
| ✥ Arrange | Mode disposition (§3.4). |
| ⇄ Room | État de la room (§3.6). |
| ⋯ | Reset, enregistrer comme preset, fenêtre toujours au premier plan, détacher un layout (Should). |

**Comportement des items** : celui défini par le layout (04 §3.4 ; clic gauche avance, clic droit recule, clic milieu change la marque, molette pour les compteurs).

### 3.4 Mode disposition [P]

Activé par *Arrange* ou `Ctrl+E`. Le tracker reste visible, avec en surimpression :

- un cadre et le nom de chaque layout ;
- des **séparateurs** déplaçables entre les zones ;
- une **poignée** pour glisser un layout vers une autre zone : en le lâchant sur le bord gauche, droit, haut ou bas d'une zone, on la coupe en deux (comme le docking d'un éditeur de code) ;
- un bouton pour masquer chaque layout.

`Esc` ou *Done* quitte le mode. La disposition est enregistrée avec la session (et partagée dans une room, 04 §8).

### 3.5 Saisie des hints [P]

Un clic sur une case de hint ouvre une petite fenêtre de saisie, à côté de la case :

```
┌─ Sometimes ───────────────────┐
│ Location  [ anju█           ] │
│   ▸ Anju's Chickens           │
│     Anju's Mask               │
│ Item      [                 ] │
│ Note      [                 ] │
└───────────────────────────────┘
```

- **Recherche au fil de la frappe** dans la liste concernée (zones, emplacements, objectifs, items), `↑` `↓` pour choisir, `Entrée` pour valider et passer au champ suivant.
- **Always** : l'emplacement est déjà rempli par le layout, le curseur commence sur l'item.
- **Dual** : deux paires emplacement / item à la suite.
- **Note** : texte libre, toujours disponible.
- `Esc` annule ; clic droit sur un hint rempli : le marquer comme traité ou l'effacer.

### 3.6 Rooms [P]

**Rejoindre** (*Join room* depuis l'accueil ou la barre d'outils) :

```
┌─ Join room ────────────────────────────┐
│ Room name  [ zelda-cup             ]   │
│            [ ⚄ Random name ]           │
│                                        │
│ ⓘ Everyone in the room shares items,   │
│   hints and layouts.                   │
│                                        │
│               [ Cancel ]  [ Join ▸ ]   │
└────────────────────────────────────────┘
```

- Si la room n'existe pas, elle est créée avec la session en cours.
- Si elle existe, la session locale est **remplacée** par celle de la room, après confirmation.
- Pack manquant : message clair (« This room needs oot-standard 1.2 ») ; avec le store (Should), bouton pour l'installer.

**Pendant la partie**, l'indicateur de la barre d'outils montre :

| Indicateur | Sens |
| --- | --- |
| ● vert + nombre | Connecté, nombre de participants |
| ● orange | Reconnexion en cours (les changements continuent localement) |
| ● rouge | Déconnecté ; bouton pour réessayer |

Menu de la room : copier le **lien de la room**, copier le **lien d'affichage** (§3.7), quitter la room.

### 3.7 Affichage pour OBS [P]

- **Lien d'affichage** d'une room : version web en **lecture seule**, sans barre d'outils, sans réaction aux clics. Pour une source navigateur OBS : aucune modification accidentelle possible.
- Fond : celui du thème ; [Should] fond transparent ou couleur de chroma (02, B-R4).
- Desktop (Should) : détacher un layout dans sa propre fenêtre, sans bordure, pour une capture de fenêtre.

### 3.8 Réglages [P]

| Section | Contenu |
| --- | --- |
| General | Langue (English seulement en v1), fenêtre toujours au premier plan, ouvrir la dernière session au démarrage. |
| Shortcuts | Liste des raccourcis, modifiables. |
| Sound | Activer / désactiver, volume (Should). |
| Packs | Dossier des packs, ouvrir le dossier, recharger. |
| Online | Adresse du serveur (pour un serveur auto-hébergé), nom affiché dans les rooms [?]. |
| Updates | Vérifier au démarrage, *Check for updates*. |

### 3.9 Packs [P]

- Liste des packs installés : nom, version, auteur, état (OK, erreurs, mise à jour disponible avec le store).
- *Open packs folder* : ouvre le dossier dans l'explorateur de fichiers, pour ajouter un pack à la main.
- Onglet **Store** (Should) : parcourir, installer, mettre à jour.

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

Le panneau disparaît dès que le pack redevient valide. Les avertissements sont dans un panneau repliable séparé.

### 3.11 Mise à jour de l'application [P]

```
┌─ Update available ─────────────────────┐
│ RawZTracker 0.5.42 (you have 0.4.37)   │
│                                        │
│ Features                               │
│  • Add dual hints                      │
│ Fixes                                  │
│  • Keep hints after a room reset       │
│                                        │
│        [ Later ]  [ Install & restart ]│
└────────────────────────────────────────┘
```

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

Sur macOS, `Cmd` remplace `Ctrl`.

---

## 5. Fenêtre (desktop) [P]

- Taille et position **mémorisées par session**.
- Option **toujours au premier plan** (pratique quand le jeu tourne sur le même écran).
- Le contenu se redimensionne avec la fenêtre selon le mode de chaque layout (`scale` ou `reflow`, 05 §6.5).

---

## 6. Identité visuelle de l'application [P]

- Interface de l'application **sobre et sombre**, pour ne pas concurrencer les layouts.
- Les couleurs, polices et icônes de l'interface sont définies une fois (jetons de design), séparément des thèmes de packs.
- [?] Garder l'esprit du menu d'accueil du PoC (artworks, badges *official* / *update*) ou partir sur quelque chose de plus neutre ?

---

## 7. Questions ouvertes

1. Au lancement : ouvrir l'**accueil**, ou directement la **dernière session** (réglable, proposé §3.8) ? Quel défaut ?
2. **Nom affiché dans les rooms** : utile pour savoir qui est connecté, ou inutile (on montre seulement le nombre de participants) ?
3. **Lien d'affichage en lecture seule** pour OBS (§3.7) : ça te convient ?
4. **Identité visuelle** de l'accueil : esprit du PoC ou plus neutre (§6) ?
5. Rejoindre une room existante **remplace** la session locale (§3.6) : d'accord ?
