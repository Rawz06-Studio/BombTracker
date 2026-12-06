//! Domain entities and rules: items, state, commands, hints, layouts, compositions.
//!
//! Layer 1 of the Clean Architecture (docs/03-rules.md §2.3): standard library
//! only, no I/O, no serialization.

pub mod asset;
pub mod composition;
pub mod game;
pub mod hint;
pub mod id;
pub mod item;
pub mod layout;
pub mod placement;
pub mod theme;
pub mod tracker;
