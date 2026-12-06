# AGENTS.md

Instructions for any AI agent (Claude, Codex, Copilot…) or new contributor working on this repository.
Read this file first, then the documents it points to. Everything decided so far is written down in this repository: do not rely on anything else.

## 1. The project in a few lines

BombTracker is an item tracker for randomizers, starting with the
[Ocarina of Time Randomizer](https://ootrandomizer.com/), for players and restreams.
It replaces two older trackers (an online one in VueJS, an offline one in Python, "LinSoTracker") and a Rust proof of concept.

Core ideas:

- **Packs** written in **YAML** describe games (items, zones, hints) and **layouts** (rows, grids, no pixel positions).
- Layouts **combine**: e.g. OoT layout + keys layout for keysanity, arranged freely in a resizable window.
- **Structured hints** (Way of the Hero, Barren, Path, Always, Sometimes, Dual, free notes).
- **Online rooms**: everyone in a room shares the same state, hints and layouts.
- **One Rust engine compiled to WebAssembly**, running everywhere: in a Tauri desktop app (Windows, macOS, Linux), in the browser and in OBS. TypeScript only draws what the engine computes.

**Status**: specification done, milestone M0 (foundations) in progress. The commands to build, run and test are in [README.md](README.md#development); run the same checks as the CI before pushing.

## 2. Where everything is

The specification lives in [`docs/`](docs/README.md). It is written **in French** (the only French part of the repository). Read the documents relevant to your task before writing code.

| Document | Read it when you work on |
| --- | --- |
| [01-analyse-existant.md](docs/01-analyse-existant.md) | Context only: the old tracker and the OoTR ecosystem. **Never** let the old format influence the new design. |
| [02-besoins.md](docs/02-besoins.md) | Requirements and the **v1 scope** (§5: Must / Should / Could / Won't). |
| [03-rules.md](docs/03-rules.md) | **Always.** Coding rules, Git, versioning, changelog. |
| [04-modele-domaine.md](docs/04-modele-domaine.md) | Domain: items, state, commands, hints, layouts, compositions, rooms. |
| [05-format-packs.md](docs/05-format-packs.md) | Pack format: folders, YAML syntax, images, validation. |
| [06-architecture.md](docs/06-architecture.md) | Crates, ports, engine ↔ renderer, sync protocol, CI, deployment, updates. |
| [07-interface.md](docs/07-interface.md) | Screens, flows, shortcuts. |
| [08-plan.md](docs/08-plan.md) | Milestones and tickets. |

### Reading the markers in the documents

| Marker | Meaning |
| --- | --- |
| **[A]** | Decided by RawZ06 (the project owner). Binding. |
| **[P]** | Proposed during the specification and accepted: binding unless RawZ06 changes it. |
| **[?]** | Still open. Ask RawZ06 before deciding. |
| ~~struck-through question~~ | Settled; the answer is next to it. |

If the code and the docs disagree, the docs win. If you need to change a decision, ask RawZ06 first, then update the doc in the same pull request.

## 3. Non-negotiable rules (summary of docs/03-rules.md)

**Languages**
- Code, identifiers, comments, commit messages, PR titles and descriptions, UI texts, error messages, `README.md`, this file: **English**.
- `docs/`: **French**, and only that folder.

**Architecture** (Clean Architecture, one crate per layer, dependencies point inward)
- `tracker-domain` (layer 1): pure, standard library only, no serde, no I/O.
- `tracker-application` (layer 2): use cases and ports (traits).
- `tracker-pack`, `tracker-view`, `tracker-protocol` (layer 3): adapters.
- `tracker-wasm`, `tracker-desktop`, `tracker-server`, `tracker-cli` (layer 4).
- The TypeScript renderer and host contain **no business rule**.
- The server never reads packs: it stores generic item states.

**Rust: explicit and readable by beginners**
- Explicit types on public signatures; one error `enum` per module; error conversions with a visible `map_err`, not an implicit `From` through `?`.
- Exhaustive `match` on our enums, no `_ =>`.
- Newtypes for identifiers (`ItemId`, `GameId`…); named constructors that check invariants.
- Forbidden: `unwrap`/`expect` outside tests, `unsafe`, glob imports (except `use super::*` in tests), custom macros, `Deref` inheritance, `Default` derived on business types, shadowing with a different meaning.
- Allowed derives: `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord`; `serde`, `tsify`, `schemars` only in adapters, only on plain data structures.
- Short functions, intention-revealing names, comments explain *why*.
- Every new dependency is justified in its pull request.

**Pack format** (docs/05)
- YAML 1.2 strict, no anchors, no tags. Keys in `snake_case`, identifiers in `kebab-case`.
- References by name, never by number or sprite position.
- **Factor, never parameterize**: fragments and styles only; no components with parameters, no variables, no loops.
- Every error stops loading and gives file, line, column and a suggestion.

## 4. How to work on a ticket

Tickets are GitHub issues, grouped by milestone, tracked on the project board
[RawZTracker](https://github.com/orgs/Rawz06-Studio/projects/3).

| Board column | Meaning | Who moves the card there |
| --- | --- | --- |
| **Todo** | Ready to be picked up | Created there |
| **In Progress** | A branch exists and work has started | The agent or developer, when starting |
| **To Test** | Pull request open, CI green, waiting for RawZ06 | The agent or developer, when the PR is ready |
| **Done** | Merged into `main` | GitHub, automatically on merge |

Steps:

1. Take the **lowest-numbered Todo issue of the current milestone**, unless RawZ06 names another one. Milestones are done in order (M5 may run in parallel with M4).
2. Move it to **In Progress**.
3. Create a branch named after the issue: `<issue-number>-<short-title>`, e.g. `8-read-pack-manifest`.
4. Read the documents the issue refers to (`05 §2` means docs/05, section 2).
5. Implement with tests. Run format, lints and tests locally.
6. Open a pull request:
   - title = **the issue title exactly** (it is already in Conventional Commits format);
   - description in English, starting with `Closes #<issue-number>`;
   - fill in the pull request template checklist.
7. Move the card to **To Test**. Do **not** merge: RawZ06 tests and merges.

**Current phase: pre-alpha** (docs/03 §6.0). During all of 0.x, until 1.0.0-rc, commit straight to `main`: no branch, no pull request, no review, no release. Still move the board cards (In Progress, then To Test), keep the CI green, and reference the issue in the commit (`Refs #<number>`). Come back to RawZ06 only with a version worth testing. At 1.0.0-rc, RawZ06 squashes the history by hand, then the pull request workflow above applies.

### Commits and versions (docs/03 §6-8)

- Conventional Commits: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `chore`, `ci`, `build`, `style`; `!` for breaking changes.
- **No private information** in commit messages, pull request titles and descriptions, code or docs: no link to an AI conversation or session (Claude, ChatGPT…), no email address, no real name. A `Co-Authored-By` line with a *noreply* address is fine. The CI refuses conversation links and email addresses.
- Pull requests are merged with a **merge commit** (no squash, no rebase). The merge commit carries the PR title; git-cliff builds `CHANGELOG.md` from merge commits only.
- App version `x.y.build`: `x` = 0 until 1.0, then migrations; `y` + 1 per merged `feat`; `build` = CI run number, never reset.
- Do not bump versions or edit `CHANGELOG.md` by hand: the CI does it.

## 5. Working with RawZ06

- Call the project owner **RawZ06**. Never use a first name.
- Ask before taking a decision that is not in the docs, and write the answer into the right document.
- Discussions with RawZ06 are in French; everything committed outside `docs/` is in English.
