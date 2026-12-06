//! Reads YAML packs into domain types, with validation and positions.
//!
//! Layer 3 of the Clean Architecture (docs/03-rules.md §2.3). The host hands
//! the files over (`PackFiles`); only `disk` reads a folder, for native hosts.

pub mod background;
pub mod diagnostic;
pub mod disk;
pub mod files;
pub mod game;
pub mod hints;
pub mod images;
pub mod layout;
pub mod manifest;
pub mod pack;
pub mod placement;
pub mod preset;
pub mod read;
pub mod suggest;
pub mod theme;
pub mod yaml;
