# BombTracker — 03. Règles de développement

> Les pratiques communes du projet, pour que tout le monde (humains et IA) écrive le code de la même façon.
> Légende : **[A]** = règle posée par RawZ06, **[P]** = proposition à valider.

---

## 1. Langues

| Quoi | Langue |
| --- | --- |
| Code : noms de types, fonctions, variables, fichiers | Anglais [A] |
| Commentaires dans le code | Anglais [A] |
| `README.md` à la racine | Anglais [A] |
| Dossier `docs/` | **Français** [A], et uniquement ce dossier. Il contient un `README.md` en anglais qui prévient que la documentation est en français. |
| Messages de commit, titres et descriptions de PR | Anglais [P] |
| Messages d'erreur et textes de l'interface | Anglais [P] (la traduction française viendra plus tard, voir 02 §5) |

---

## 2. Principes : Clean Code et Clean Architecture [A]

Le code suit les principes de Robert C. Martin (*Clean Code*, *Clean Architecture*), pour rester maintenable sur la durée.

### 2.1 Clean Code

- **Noms qui disent l'intention** : `unlocked_stage_count`, pas `n` ni `cnt`. Pas d'abréviations, sauf celles du domaine (`woth`, `mq`) définies dans le glossaire (§9).
- **Fonctions courtes qui font une seule chose**, à un seul niveau d'abstraction. Repère : si une fonction ne tient pas sur un écran, on la découpe.
- **Peu d'arguments** : au-delà de trois, on regroupe dans une structure nommée.
- **Pas d'effet de bord caché** : une fonction qui s'appelle `is_…` ou `get_…` ne modifie rien.
- **Pas de valeurs magiques** : les constantes sont nommées.
- **Pas de code mort ni commenté** : Git garde l'historique.
- **Commentaires** : ils expliquent le *pourquoi*, jamais le *quoi*. Si un commentaire explique ce que fait le code, on renomme ou on découpe plutôt. Chaque élément public a une doc comment (`///`).
- **Règle du boy-scout** : on laisse le code un peu plus propre qu'on l'a trouvé, dans le périmètre de la tâche.

### 2.2 SOLID, appliqué à Rust

| Principe | En pratique |
| --- | --- |
| Responsabilité unique | Un module = une raison de changer. Un fichier qui dépasse ~300 lignes est un signal de découpage. |
| Ouvert / fermé | On ajoute un comportement d'item en ajoutant un type, pas en allongeant un `match` géant éparpillé dans le code. |
| Substitution de Liskov | Toute implémentation d'un trait respecte le contrat documenté du trait. |
| Ségrégation des interfaces | Des traits petits et ciblés (`PackSource`, `SaveStore`) plutôt qu'un gros trait fourre-tout. |
| Inversion des dépendances | Le domaine définit les traits dont il a besoin ; les couches extérieures les implémentent. |

### 2.3 Clean Architecture : les couches

La **règle de dépendance** : les dépendances pointent **toujours vers l'intérieur**. Le domaine ne connaît ni YAML, ni WASM, ni Tauri, ni le réseau.

```
            ┌─────────────────────────────────────────────┐
            │ 4. Frameworks & drivers                     │
            │    Tauri · wasm-bindgen · axum · rendu TS   │
            │  ┌───────────────────────────────────────┐  │
            │  │ 3. Adaptateurs                        │  │
            │  │    lecture YAML · client de sync      │  │
            │  │    arbre de vue · stockage            │  │
            │  │  ┌─────────────────────────────────┐  │  │
            │  │  │ 2. Cas d'usage (application)    │  │  │
            │  │  │    activer un item · combiner   │  │  │
            │  │  │    des layouts · rejoindre room │  │  │
            │  │  │  ┌───────────────────────────┐  │  │  │
            │  │  │  │ 1. Domaine (entités)      │  │  │  │
            │  │  │  │    items · état · hints   │  │  │  │
            │  │  │  │    composition · jeu      │  │  │  │
            │  │  │  └───────────────────────────┘  │  │  │
            │  │  └─────────────────────────────────┘  │  │
            │  └───────────────────────────────────────┘  │
            └─────────────────────────────────────────────┘
```

[P] Chaque couche est une **crate** séparée : le compilateur refuse alors toute dépendance dans le mauvais sens.

| Couche | Crates |
| --- | --- |
| 1. Domaine | `tracker-domain` (bibliothèque standard uniquement) |
| 2. Cas d'usage | `tracker-application` (cas d'usage et ports) |
| 3. Adaptateurs | `tracker-pack` (YAML), `tracker-view` (arbre de vue), `tracker-protocol` (synchro) |
| 4. Frameworks | `tracker-wasm`, `tracker-desktop`, `tracker-server`, `tracker-cli` |

Le détail des crates, de leurs rôles et de leurs dépendances est dans [06-architecture.md](06-architecture.md) §2.

Règles associées :

- Le **domaine** n'a ni `serde`, ni E/S, ni horloge, ni aléatoire : il est pur et testable sans rien.
- Les données traversent les frontières sous forme de **structures simples** (DTO). Le format YAML et le format réseau ont leurs propres structures, converties explicitement en types du domaine.
- Le **rendu TypeScript** ne contient aucune règle métier (02 §3).

---

## 3. Rust accessible aux débutants, explicite plutôt qu'implicite [A]

Le code doit pouvoir être lu par quelqu'un qui débute en Rust. Quand une écriture concise cache ce qui se passe, on préfère la version explicite.

### Préférer

- **Types explicites** sur toutes les signatures publiques, et sur les variables quand le type n'est pas évident à la lecture.
- **Erreurs explicites** : un `enum` d'erreur par module, avec des variantes nommées. Les conversions d'erreur se font avec `map_err(...)` visible, plutôt qu'avec un `From` implicite déclenché par `?`. [A] Validé, même si c'est plus verbeux.
- **`match` exhaustif** sur nos propres enums, sans `_ =>` : ajouter une variante doit faire échouer la compilation aux endroits concernés.
- **Boucles `for` claires** quand une chaîne d'itérateurs dépasse deux ou trois étapes ou devient difficile à lire.
- **Imports nommés** : `use crate::domain::item::Item;`.
- **Propriété simple** : on clone une petite valeur plutôt que d'introduire des durées de vie compliquées. Les durées de vie explicites ne sont utilisées que lorsqu'elles sont nécessaires.
- **Newtypes** pour les identifiants (`ItemId`, `GameId`, `LayoutId`) plutôt que des `String` ou des `u32` interchangeables.
- **Constructeurs nommés** (`Counter::with_max(100)`) qui valident leurs invariants.

### Éviter

- `unwrap()` et `expect()` hors des tests. Exception documentée : un invariant prouvé localement, avec un commentaire qui l'explique.
- `unsafe` : interdit (`#![forbid(unsafe_code)]` dans chaque crate).
- Les imports globaux (`use foo::*`), sauf `use super::*` dans les modules de test.
- Les **macros maison** (`macro_rules!`, macros procédurales) : on écrit le code.
- `impl Deref` pour simuler de l'héritage.
- Les conversions implicites surprenantes (`From`/`Into` entre types métier sans lien évident).
- `Default` dérivé sur un type dont la valeur par défaut a un sens métier : on écrit un constructeur nommé.
- Les traits génériques et les types associés quand une fonction simple ou un `enum` suffit.
- Le shadowing d'une variable par une valeur de sens différent.

### Macros dérivées autorisées

`Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord`, et `serde::Serialize` / `Deserialize` dans les adaptateurs uniquement. Toute autre dépendance à macro se discute avant d'être ajoutée.

---

## 4. Tests [P]

- Le **domaine** et les **cas d'usage** sont couverts par des tests unitaires, sans E/S.
- Les tests portent sur le **comportement** (« cliquer deux fois sur le Hookshot donne le Longshot »), pas sur l'implémentation.
- Noms de tests en phrase anglaise : `clicking_twice_upgrades_hookshot_to_longshot`.
- Structure **Arrange / Act / Assert**, visible par des lignes vides.
- Un test charge et valide **tous les packs officiels** du dépôt.
- Un bug corrigé arrive avec le test qui le reproduit.

---

## 5. Outils et qualité [P]

- `cargo fmt` : formatage imposé, vérifié par la CI.
- `cargo clippy -- -D warnings` : aucun avertissement accepté. Lints supplémentaires activés au niveau du workspace (dont `clippy::unwrap_used`, `clippy::expect_used`, `clippy::wildcard_imports`, `clippy::wildcard_enum_match_arm`).
- TypeScript en mode `strict`, formaté et vérifié par la CI.
- La CI lance formatage, lint et tests sur chaque PR ; rien n'est fusionné si elle échoue.
- **Dépendances** : chaque nouvelle crate ou paquet npm est justifié (pourquoi, alternatives, maintenance). On en garde le moins possible.

---

## 6. Git

### 6.0 Open source et point de départ [A]

- Le projet est **open source**. ~~Licence à choisir~~ → [A] **MIT** pour le tracker (`LICENSE`) : n'importe qui peut reprendre le code, à condition de garder la mention qu'il vient de BombTracker (le copyright de RawZ06). Les packs du registre sont sous **CC0** : chacun en fait ce qu'il veut, avec les crédits de LinSoraK (gabarits LinSoTracker repris) et de ZorroDisco (trackers Compact). Les images des jeux appartiennent à Nintendo : elles ne sont pas couvertes par ces licences et sont utilisées dans le cadre d'un outil de fans, non commercial, comme les wikis.
- L'historique actuel (cahier des charges, premiers essais) est **provisoire**. Quand le projet sera publiable, tout l'historique sera **réduit à un seul commit de départ**, et les règles ci-dessous s'appliqueront à partir de ce point.
- [A] **Phase pré-alpha** : pendant toute la **0.x**, jusqu'à la **1.0.0-rc**, on pousse directement sur `main`, sans PR, sans review et sans release. Les cartes du kanban passent quand même par *In Progress* puis *To Test*.
- [A] À la 1.0.0-rc, RawZ06 réduit l'historique **à la main** ; la première review, la première PR et la première release (lancée à la main) ouvrent les cycles normaux décrits ci-dessous.
- [A] **Fait le 6 décembre 2026** : l'historique est réduit à un commit de départ, les tags et releases 0.x sont supprimés (ils gardaient l'ancien historique accessible). La phase pré-alpha est terminée : tout passe par une PR.

### 6.1 Branches et PR

- [P] Branche principale `main`, toujours fonctionnelle.
- [A] **Une PR = un ticket.** Petite et relisible.
- [A] Fusion par **merge commit**, pas de squash. Réglage GitHub : le message du merge commit est **le titre de la PR** (*Settings → General → Pull Requests → Allow merge commits → Default message: Pull request title and description*). Squash et rebase merge sont désactivés.
- [P] Pas de secrets dans le dépôt.

### 6.1 bis Suivi des tickets : kanban GitHub [A]

Les tickets sont des **issues GitHub**, une par ticket du plan (08), rangées par milestone, et suivies sur le projet [RawZTracker](https://github.com/orgs/Rawz06-Studio/projects/3).

| Colonne | Sens | Qui y déplace la carte |
| --- | --- | --- |
| **Todo** | Prêt à être pris | Création |
| **In Progress** | Une branche existe, le travail a commencé | Celui qui prend le ticket (humain ou agent) |
| **To Test** | PR ouverte, CI verte, en attente de RawZ06 | Celui qui ouvre la PR |
| **Done** | Fusionné dans `main` | GitHub, automatiquement à la fusion |

- Branche nommée d'après l'issue : `<numéro>-<titre-court>` (ex. `8-read-pack-manifest`).
- Titre de la PR = **titre de l'issue**, à l'identique ; description qui commence par `Closes #<numéro>`, et checklist du modèle de PR remplie.
- **RawZ06 teste et fusionne.** Un agent ne fusionne jamais lui-même.

### 6.1 ter Travail par des agents [A]

Le projet est conçu pour être réalisé en partie par des agents IA (Claude ou autre). Le fichier [`AGENTS.md`](../AGENTS.md) à la racine (en anglais) résume tout ce qu'un agent doit savoir sans autre contexte : le projet, les documents à lire, les règles, le workflow des tickets. `CLAUDE.md` ne fait que l'importer.

- Toute décision prise en discussion est **écrite dans le document concerné** : rien ne doit vivre seulement dans une conversation.
- `AGENTS.md` est mis à jour dans la même PR qu'un changement de règle ou de workflow.

### 6.2 Messages de commit : Conventional Commits [A]

Format : `<type>(<portée optionnelle>): <description>`, en anglais, à l'impératif.

```
feat(items): add counter items for gold skulltulas
fix(sync): keep hints after a room reset
feat(format)!: rename `stages` to `steps` in item files
```

| Type | Usage | Effet sur la version |
| --- | --- | --- |
| `feat` | Nouvelle fonctionnalité | `y + 1` |
| `fix` | Correction de bug | build seulement |
| `perf`, `refactor` | Performance, restructuration sans changement visible | build seulement |
| `docs`, `test`, `chore`, `ci`, `build`, `style` | Le reste | build seulement |
| `!` après le type | Changement cassant, migration nécessaire | `x + 1` |

- Le **titre de chaque PR** suit ce format : c'est lui qui devient le merge commit, donc la ligne du changelog. La CI vérifie le titre.
- Les commits **à l'intérieur d'une branche** suivent aussi la convention, mais n'apparaissent pas dans le changelog : on peut y avancer par petits pas.
- [A] **Aucune information privée** dans les messages de commit, les titres et descriptions de PR, le code ou la doc : pas de lien vers une conversation ou une session d'assistant (Claude, ChatGPT…), pas d'adresse e-mail, pas de nom réel. Une ligne `Co-Authored-By` avec une adresse *noreply* reste permise, comme le pied de page *Generated by Claude Code* qui ne pointe que vers le produit (`claude.ai/code`, sans rien après) : le nom de l'outil n'est pas privé, ce qu'on se dit dans la conversation l'est. *(Retour de RawZ06.)* La CI refuse les liens de conversation et les adresses e-mail (job *No private information*, `.github/scripts/check-private.sh`). *(Retour de RawZ06.)*

---

## 7. Versioning [A]

Il y a trois versions distinctes, chacune avec son rôle.

### 7.1 L'application : `x.y.build`

Une seule version pour tout le workspace (client desktop, version web, serveur).

| Partie | Quand elle change |
| --- | --- |
| `x` majeure | `0` pendant toute l'alpha / beta. `1` à la sortie officielle. `2`, `3`… à chaque **migration** (changement cassant pour les packs ou les sauvegardes). Le passage de `0` à `1` se fait **à la main** (lancement manuel du workflow *Release* avec l'option *major*) ; pendant la `0.x`, un changement cassant `!` ne fait qu'ajouter 1 à `y`. |
| `y` mineure | `+ 1` à chaque **ticket livré** (PR `feat` fusionnée). Revient à `0` quand `x` change. |
| `build` | `+ 1` à **chaque build** de la CI. **Ne revient jamais à zéro** : c'est le numéro d'exécution de la CI. |

Un correctif ne change que le build. Exemple :

```
0.4.37   ticket « hints » livré
0.4.38   le déploiement de 0.4.37 a échoué : nouveau build
0.4.41   déployé, mais des utilisateurs signalent un bug : correctif, nouveau build
0.5.42   ticket suivant livré
1.0.60   sortie officielle
```

Le format reste syntaxiquement compatible SemVer, ce qu'exige le système de mise à jour de Tauri.

#### Release candidates : `x.y.build-rc.n` [A]

Avant une sortie officielle, les versions à valider portent un suffixe `-rc.<n>` : `1.0.45-rc.1`, `1.0.48-rc.2`, `1.0.49-rc.2`, puis `1.0.52` une fois tout validé et publié.

- Le **build reste le troisième nombre**, comme partout ailleurs. SemVer impose trois nombres avant le tiret : `1.0-rc-1.45` n'est pas valide et l'updater de Tauri le refuserait.
- L'ordre SemVer est le bon : `1.0.45-rc.1 < 1.0.48-rc.2 < 1.0.49-rc.2 < 1.0.52`. Le build ne revenant jamais à zéro, la version finale passe toujours après la dernière rc, et les testeurs la reçoivent par la mise à jour automatique.
- `n` est une étiquette (« deuxième série de tests ») : c'est le build qui ordonne les versions.
- Les rc sont publiées comme des **releases normales** sur GitHub, pas comme des pré-releases : `releases/latest` ignore les pré-releases (06 §9).
- [A] **Tout est automatique à la fusion** (retour de RawZ06) : chaque PR fusionnée sur `main` publie une release, sans lancer de workflow à la main. Seule exception : le passage d'une rc à la version stable se fait en lançant *Release* à la main avec *stable* (il garde `x.y`).
- [A] Pendant une série de rc, `x.y` ne bougent pas (`1.0.build-rc.n`) et seul `n` avance : une PR `feat`, cassante (`!`) ou non, donne la rc suivante ; un `fix` (ou tout autre type) ne change que le build.
- [A] Après la sortie stable (`x.y.build`) : un `feat` fait `y + 1`, une refonte générale (`!`) fait `x + 1`, un `fix` ne change que le build (tableau ci-dessus).
- [P] Le workflow *Release* lancé à la main : *stable* retire le suffixe (la sortie) ; *rc* force la rc suivante et *same* suit les règles ci-dessus, en secours.

```
0.9.58          dernier ticket livré
1.0.60-rc.1     Release à la main : major + rc
1.0.63-rc.1     fix fusionné : seul le build change
1.0.65-rc.2     feat fusionnée : rc suivante
1.0.70          Release à la main : stable, la sortie officielle
```

### 7.2 Les packs : `version` + `tracker`

Chaque pack déclare deux champs distincts, qui répondent à deux questions différentes :

```yaml
version: 2.1.0   # l'historique du pack lui-même
tracker: "0.6"   # la version du tracker pour laquelle il a été pensé
```

**`version`** (`x.y.z`, propre au pack, géré par son auteur) :

| Partie | Quand elle change |
| --- | --- |
| `x` | Changement cassant pour les utilisateurs du pack : items renommés ou supprimés (les sauvegardes et les rooms ne correspondent plus). |
| `y` | Ajout : nouveaux items, nouveau layout. |
| `z` | Correction : image, position, faute de frappe. |

Le store s'appuie sur ce champ pour signaler les mises à jour et résoudre les dépendances entre packs (`oot-items >= 2.0`).

**`tracker`** (`x.y` de l'application) : la version minimale du tracker pour laquelle le pack a été écrit.

| Tracker installé | Pack `tracker: "0.6"` |
| --- | --- |
| `0.6.x`, `0.9.x` (même majeure, mineure ≥ 6) | Chargé. |
| `0.5.x` (mineure plus ancienne) | Refusé : « ce pack demande le tracker 0.6 ou plus récent ». |
| `1.x.x` (autre majeure) | Refusé : « ce pack doit être migré vers le tracker 1 ». |

### 7.3 Le protocole de synchro

Un numéro entier, envoyé à la connexion à une room. Il ne change que lorsque les messages changent de façon incompatible. Le serveur refuse un client d'une autre version avec un message clair (« mettez à jour votre tracker »), pour qu'un vieux client ne puisse pas corrompre une room.

---

## 8. Changelog et releases [A]

- `CHANGELOG.md` à la racine, en anglais, au format [Keep a Changelog](https://keepachangelog.com/).
- Généré par **git-cliff** ([`cliff.toml`](../cliff.toml)), qui ne liste que les **merge commits** : une PR = une entrée. Les commits internes aux branches n'apparaissent pas.
- Les entrées sont groupées par type : *Features* (`feat`), *Fixes* (`fix`), *Breaking changes* (`!`). Les types `docs`, `chore`, `ci`… n'apparaissent pas.
- Le workflow *Release* ([`release.yml`](../.github/workflows/release.yml)), à chaque fusion sur `main` dont la CI est verte :
  1. calcule la version ([`next-version.sh`](../.github/scripts/next-version.sh) : `x` et `y` d'après les merge commits depuis le dernier tag, `build` = numéro d'exécution du workflow) ;
  2. met à jour `CHANGELOG.md` et la version dans `Cargo.toml`, `Cargo.lock` et `package.json`, dans un commit `chore(release): vX.Y.BUILD [skip ci]` ;
  3. tague `vX.Y.BUILD`, publie la release GitHub avec les notes de version, puis construit et y attache les installeurs (macOS Apple Silicon et Intel, Windows, Linux).
- [P] Tant que le dépôt est **privé**, la release ne part **pas automatiquement** (les minutes de CI sont payantes, dix fois plus sur macOS) : on la lance à la main depuis l'onglet *Actions*. Elle devient automatique dès que le dépôt est public.

---

## 9. Glossaire

| Terme | Sens |
| --- | --- |
| Pack | Ensemble distribuable : données d'un jeu et/ou layouts, thème, images. |
| Layout | Présentation d'items (lignes, grilles…) dans un fichier YAML. |
| Composition | Ensemble de layouts combinés et leur disposition dans la fenêtre. |
| Room | Session partagée en ligne entre plusieurs trackers. |
| WotH | *Way of the Hero* : zone qui contient un objet requis. |
| Barren | Zone qui ne contient aucun objet requis. |
| MQ | *Master Quest* : version alternative d'un donjon. |
