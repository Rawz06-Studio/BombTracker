//! Games: what a game pack describes, without any position (docs/04-modele-domaine.md §2).

use crate::id::GameId;
use crate::item::ItemDefinition;

/// A game and its items, in the order the pack declares them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub id: GameId,
    pub name: String,
    pub items: Vec<ItemDefinition>,
}
