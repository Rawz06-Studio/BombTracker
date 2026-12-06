<p align="center"><img src="assets/brand/logo.svg" alt="BombTracker" width="420"></p>

<p align="center">
  <a href="https://github.com/Rawz06-Studio/BombTracker/actions/workflows/ci.yml"><img src="https://github.com/Rawz06-Studio/BombTracker/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/Rawz06-Studio/BombTracker/releases/latest"><img src="https://img.shields.io/github/v/release/Rawz06-Studio/BombTracker?include_prereleases&label=release" alt="Latest release"></a>
  <a href="https://github.com/Rawz06-Studio/BombTracker/releases"><img src="https://img.shields.io/github/downloads/Rawz06-Studio/BombTracker/total?label=downloads" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Rawz06-Studio/BombTracker?label=licence" alt="Licence: MIT"></a>
  <a href="https://bombtracker.rawz06.fr"><img src="https://img.shields.io/badge/web-bombtracker.rawz06.fr-e7bf40" alt="Web version"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Web-5b8def" alt="Platforms: Windows, macOS, Linux, Web">
</p>

<p align="center">
  <b>An item tracker for randomizers, built for players and restreams.</b><br>
  Starting with the <a href="https://ootrandomizer.com/">Ocarina of Time Randomizer</a>.
</p>

<p align="center">
  <a href="https://bombtracker.rawz06.fr"><b>Open in the browser</b></a> ·
  <a href="#installing"><b>Download</b></a> ·
  <a href="PACKS.md"><b>Write a pack</b></a>
</p>

> [!NOTE]
> **Release candidate.** BombTracker 1.0 is being tested before its stable
> release. Report anything odd in the
> [issues](https://github.com/Rawz06-Studio/BombTracker/issues).

> [!WARNING]
> **Most of the code is written by an AI coding assistant**, under the
> direction of a developer who designed the project, set its rules and reviews
> the result. See [How AI is used](#how-ai-is-used).

## Features

- **Packs** in short, readable YAML: items, hints and layouts laid out in rows
  and grids, never in pixel positions. Install them in one click from the
  [pack store](https://github.com/Rawz06-Studio/BombTracker-packs), or
  [write your own](PACKS.md).
- **Layouts that combine**: the OoT layout with the keys layout for
  keysanity, the hints next to them, arranged freely in a resizable window.
- **Structured hints**: Way of the Hero, Barren, Path, Always, Sometimes, Dual
  and free notes.
- **Online rooms**: everyone in a room shares the same items, hints and
  layouts, live.
- **Everywhere the same**: one engine written in Rust and compiled to
  WebAssembly runs the desktop app, the web version and OBS browser sources.

## Installing

### In the browser, nothing to install

Open **[bombtracker.rawz06.fr](https://bombtracker.rawz06.fr)**. It works in
any recent browser, and as an OBS browser source.

### Desktop app

| Platform | Download | Updates itself |
| --- | --- | --- |
| Windows 10 and 11 (64-bit) | [BombTracker-Windows-setup.exe](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Windows-setup.exe) | Yes |
| macOS (Apple Silicon and Intel) | [BombTracker-macOS.dmg](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-macOS.dmg) | Yes |
| Linux, any distribution (x86-64) | [BombTracker-Linux.AppImage](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Linux.AppImage) | Yes |
| Debian, Ubuntu and derivatives (x86-64) | [BombTracker-Linux-Debian-Ubuntu.deb](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Linux-Debian-Ubuntu.deb) | No |

These links always give the latest version. Every version is on the
[releases page](https://github.com/Rawz06-Studio/BombTracker/releases). The
app is not signed, so your system warns you the first time: the
[installation guide](INSTALL.md) shows what to click.

## Self-hosting

Each release publishes a Docker image with the room server and the web app:

```bash
docker run -p 3000:3000 ghcr.io/rawz06-studio/bombtracker:latest
```

The web app is then on http://localhost:3000. Put it behind a reverse proxy for
HTTPS. The settings are environment variables (`BIND`, `ROOM_IDLE_TIMEOUT`,
`MAX_ROOMS`), listed in [docs/06-architecture.md](docs/06-architecture.md) §9.

## Development

Prerequisites:

- [rustup](https://rustup.rs): the toolchain pinned in `rust-toolchain.toml` installs itself.
- Node.js 24 and [pnpm](https://pnpm.io).
- The wasm-bindgen CLI, at the version of the `wasm-bindgen` crate in `Cargo.lock`:
  `cargo install wasm-bindgen-cli --version <version> --locked`.
- On Linux, the [Tauri system libraries](https://tauri.app/start/prerequisites/).

| Command | What it does |
| --- | --- |
| `pnpm install` | Install the web tooling |
| `pnpm dev` | Build the engine to WebAssembly and serve the web app on http://localhost:5173 |
| `pnpm desktop` | Run the desktop app |
| `pnpm build` | Build the web app into `dist/` |
| `pnpm tauri build` | Build the desktop installers. The update packages are signed, so set `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, or add `--config '{"bundle":{"createUpdaterArtifacts":false}}'` |
| `cargo run -p tracker-server` | Run the room server on http://localhost:3000 (`pnpm dev` forwards `/ws` to it; `WEB_DIR=dist` also serves the built web app) |
| `pnpm check` | Format and lint the TypeScript |
| `cargo fmt --all` | Format the Rust code |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint the Rust code |
| `cargo test --workspace` | Run the tests |

## Documentation

- [Writing a pack](PACKS.md): the guide for pack authors.
- [`docs/README.md`](docs/README.md): the full specification (in French).

## Contributing

Work is tracked in GitHub issues and on the
[project board](https://github.com/orgs/Rawz06-Studio/projects/3).
AI agents and new contributors start with [`AGENTS.md`](AGENTS.md).

## Licence

BombTracker is under the [MIT licence](LICENSE): anyone may reuse, change and
share it, as long as they keep the copyright notice that says it comes from
BombTracker.

The packs of the [pack store](https://github.com/Rawz06-Studio/BombTracker-packs)
have their own licence, written there. The game images they show belong to
Nintendo, not to this project. BombTracker is a non-commercial fan tool,
not affiliated with or endorsed by Nintendo.

## How AI is used

BombTracker is built with an AI coding assistant. Here is what that means.

- **The idea is human.** BombTracker is RawZ06's idea: what the tracker does,
  for whom, and how it should feel come from RawZ06, not from the AI. It
  replaces two older trackers and a Rust proof of concept.
- **The architecture is decided and checked by a developer.** RawZ06 chose the
  architecture and wrote it down as rules that every change must follow
  ([`docs/03-rules.md`](docs/03-rules.md)): Clean Architecture with one crate
  per layer, a single Rust engine shared by the desktop app, the browser and
  OBS, no business rule in the TypeScript, explicit Rust readable by
  beginners, a strict pack format with precise errors. Every decision in the
  specification is marked: **[A]** decided by RawZ06, **[P]** proposed and
  accepted, **[?]** still open. This is not a project prompted without
  knowledge of the code: the AI works inside these rules, and the CI enforces
  them (formatting, strict lints, tests, pack validation).
- **The AI is used as a coder.** It writes code, tests and documentation for
  one ticket at a time, following the rules above. It does not decide what the
  tracker does: when a detail is missing from the specification, it may only
  propose one, marked **[P]** in the documents, and RawZ06 reviews it.
- **Releases are tested by a human.** Before the first stable release, RawZ06
  tests the whole app by hand, end to end. Until then, releases are marked as
  pre-releases.

Instructions given to AI agents are in [`AGENTS.md`](AGENTS.md).
