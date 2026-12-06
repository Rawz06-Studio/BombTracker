//! Messages exchanged with the room server (docs/06-architecture.md §6).
//!
//! Layer 3 of the Clean Architecture (docs/03-rules.md §2.3). The server knows
//! no game: a room holds a generic state, items and hints are kept by name,
//! and every change carries an absolute value, so that receiving it twice
//! changes nothing.

pub mod client;
pub mod message;
pub mod state;
pub mod store;

/// The version of the protocol (docs/03-rules.md §7.3). Increase it when
/// messages change in a way an older client cannot read.
/// 2: splits lost their shares, layouts keep their size.
pub const PROTOCOL_VERSION: u32 = 2;
