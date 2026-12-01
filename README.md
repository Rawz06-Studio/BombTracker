# RawZTracker

An item tracker for randomizers, starting with the
[Ocarina of Time Randomizer](https://ootrandomizer.com/), built for players and
restreams.

> **Status: specification.** There is no code yet. The project is being
> specified in [`docs/`](docs/), which is written in **French**.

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

## Documentation

See [`docs/README.md`](docs/README.md).

## Contributing

Work is tracked in GitHub issues and on the
[project board](https://github.com/orgs/Rawz06-Studio/projects/3).
AI agents and new contributors start with [`AGENTS.md`](AGENTS.md).
