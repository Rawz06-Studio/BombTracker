# RawZTracker — 03. Règles de développement

> Les pratiques communes du projet, pour que tout le monde (humains et IA) écrive le code de la même façon.
> Légende : **[A]** = règle posée par Alexandre, **[P]** = proposition à valider.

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

- **Noms qui disent l'intention** : `unlocked_stage_count`, pas `n` ni `cnt`. Pas d'abréviations, sauf celles du domaine (`woth`, `mq`) définies dans le glossaire (§7).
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

| Crate | Couche | Dépend de |
| --- | --- | --- |
| `tracker-domain` | 1. Entités et règles métier pures | rien (bibliothèque standard uniquement) |
| `tracker-application` | 2. Cas d'usage, traits des ports (`PackSource`, `SaveStore`, `SyncClient`) | `domain` |
| `tracker-adapters` | 3. YAML → domaine, domaine → arbre de vue, protocole de sync | `application`, `domain` |
| `tracker-wasm` | 4. Point d'entrée WASM exposé au rendu | toutes les précédentes |
| `tracker-desktop` | 4. Application Tauri | `wasm` côté web, `adapters` côté natif |
| `tracker-server` | 4. Serveur axum (rooms) | `adapters` (protocole), `domain` |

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

## 6. Git [P]

- Branche principale `main`, toujours fonctionnelle.
- Une branche et une PR par sujet ; PR petites et relisibles.
- Messages de commit en anglais, à l'impératif, qui expliquent le pourquoi : `Add counter items for gold skulltulas`.
- Pas de secrets dans le dépôt.

---

## 7. Glossaire

| Terme | Sens |
| --- | --- |
| Pack | Ensemble distribuable : données d'un jeu et/ou layouts, thème, images. |
| Layout | Présentation d'items (lignes, grilles…) dans un fichier YAML. |
| Composition | Ensemble de layouts combinés et leur disposition dans la fenêtre. |
| Room | Session partagée en ligne entre plusieurs trackers. |
| WotH | *Way of the Hero* : zone qui contient un objet requis. |
| Barren | Zone qui ne contient aucun objet requis. |
| MQ | *Master Quest* : version alternative d'un donjon. |
