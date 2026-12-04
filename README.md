<p align="center"><img src="assets/brand/logo.svg" alt="RawZTracker" width="420"></p>

# RawZTracker

An item tracker for randomizers, starting with the
[Ocarina of Time Randomizer](https://ootrandomizer.com/), built for players and
restreams.

> **Status: early development** (milestone M0). The specification is in
> [`docs/`](docs/), which is written in **French**.

## Goals

- Layouts written in short, readable YAML files, laid out in rows and grids
  instead of pixel positions.
- Layouts that combine: for example the OoT layout with the keys layout for
  keysanity, arranged freely in a resizable window.
- Structured hints.
- Shared online rooms, so several people can track the same game.
- One engine written in Rust and compiled to WebAssembly, running in the desktop
  app (Windows, macOS, Linux, with Tauri), in the browser and in OBS.
- A layout store hosted on GitHub.

## Installing

Download the app for Windows, macOS or Linux from the
[latest release](https://github.com/Rawz06-Studio/RawZTracker/releases/latest).
The [installation guide](INSTALL.md) explains the warning your system shows the
first time, since the app is not signed.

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

See [`docs/README.md`](docs/README.md).

## Contributing

Work is tracked in GitHub issues and on the
[project board](https://github.com/orgs/Rawz06-Studio/projects/3).
AI agents and new contributors start with [`AGENTS.md`](AGENTS.md).
