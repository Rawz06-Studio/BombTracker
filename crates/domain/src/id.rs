//! Identifiers: the names pack authors choose, and the typed ids built on them.
//!
//! Every id has its own type, so an item id can never be passed where a game id
//! is expected (docs/03-rules.md §3).

use std::fmt;

/// A name chosen by a pack author: lowercase letters, digits and hyphens,
/// such as `hookshot` or `forest-medallion` (docs/05-format-packs.md §1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Identifier(String);

/// Why a text is not a valid identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentifierError {
    Empty,
    InvalidCharacter { character: char },
    HyphenAtTheEdge,
}

impl fmt::Display for IdentifierError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentifierError::Empty => write!(formatter, "an identifier cannot be empty"),
            IdentifierError::InvalidCharacter { character } => write!(
                formatter,
                "an identifier only contains lowercase letters, digits and hyphens, not {character:?}"
            ),
            IdentifierError::HyphenAtTheEdge => {
                write!(formatter, "an identifier cannot start or end with a hyphen")
            }
        }
    }
}

impl Identifier {
    /// Checks that `text` follows the identifier convention.
    pub fn parse(text: &str) -> Result<Identifier, IdentifierError> {
        if text.is_empty() {
            return Err(IdentifierError::Empty);
        }
        for character in text.chars() {
            let is_allowed: bool =
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-';
            if !is_allowed {
                return Err(IdentifierError::InvalidCharacter { character });
            }
        }
        if text.starts_with('-') || text.ends_with('-') {
            return Err(IdentifierError::HyphenAtTheEdge);
        }
        Ok(Identifier(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A pack, such as `oot-standard`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackId(Identifier);

impl PackId {
    pub fn new(name: Identifier) -> PackId {
        PackId(name)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for PackId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A game, such as `oot` or `mm`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GameId(Identifier);

impl GameId {
    pub fn new(name: Identifier) -> GameId {
        GameId(name)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for GameId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// An item, always qualified by its game: `oot/hookshot` and `mm/hookshot` are
/// two different items (docs/04-modele-domaine.md §2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId {
    game: GameId,
    name: Identifier,
}

impl ItemId {
    pub fn new(game: GameId, name: Identifier) -> ItemId {
        ItemId { game, name }
    }

    /// Reads an id written as `game/name`, such as `oot/hookshot`.
    pub fn parse(text: &str) -> Result<ItemId, IdentifierError> {
        let (game, name) = text
            .split_once('/')
            .ok_or(IdentifierError::InvalidCharacter { character: '/' })?;
        Ok(ItemId {
            game: GameId::new(Identifier::parse(game)?),
            name: Identifier::parse(name)?,
        })
    }

    pub fn game(&self) -> &GameId {
        &self.game
    }

    pub fn name(&self) -> &Identifier {
        &self.name
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.game, self.name)
    }
}

/// A layout of a pack, such as `compact`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayoutId {
    pack: PackId,
    name: Identifier,
}

impl LayoutId {
    pub fn new(pack: PackId, name: Identifier) -> LayoutId {
        LayoutId { pack, name }
    }

    /// Reads an id written as `pack/name`, such as `oot-standard/compact`.
    pub fn parse(text: &str) -> Result<LayoutId, IdentifierError> {
        let (pack, name) = text
            .split_once('/')
            .ok_or(IdentifierError::InvalidCharacter { character: '/' })?;
        Ok(LayoutId {
            pack: PackId::new(Identifier::parse(pack)?),
            name: Identifier::parse(name)?,
        })
    }

    pub fn pack(&self) -> &PackId {
        &self.pack
    }

    pub fn name(&self) -> &Identifier {
        &self.name
    }
}

impl fmt::Display for LayoutId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.pack, self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_accept_lowercase_letters_digits_and_hyphens() {
        let identifier = Identifier::parse("forest-medallion-2");

        assert_eq!(identifier.unwrap().as_str(), "forest-medallion-2");
    }

    #[test]
    fn identifiers_refuse_uppercase_letters() {
        let identifier = Identifier::parse("Hookshot");

        assert_eq!(
            identifier,
            Err(IdentifierError::InvalidCharacter { character: 'H' })
        );
    }

    #[test]
    fn identifiers_refuse_spaces_and_underscores() {
        assert!(Identifier::parse("fire arrow").is_err());
        assert!(Identifier::parse("fire_arrow").is_err());
    }

    #[test]
    fn identifiers_refuse_an_empty_text() {
        assert_eq!(Identifier::parse(""), Err(IdentifierError::Empty));
    }

    #[test]
    fn identifiers_refuse_a_hyphen_at_the_edge() {
        assert_eq!(
            Identifier::parse("-bow"),
            Err(IdentifierError::HyphenAtTheEdge)
        );
        assert_eq!(
            Identifier::parse("bow-"),
            Err(IdentifierError::HyphenAtTheEdge)
        );
    }

    #[test]
    fn item_ids_are_read_back_from_their_text() {
        let item = ItemId::parse("oot/hookshot").unwrap();

        assert_eq!(item.game().as_str(), "oot");
        assert_eq!(item.name().as_str(), "hookshot");
        assert!(ItemId::parse("hookshot").is_err());
    }

    #[test]
    fn item_ids_are_written_with_their_game() {
        let game = GameId::new(Identifier::parse("oot").unwrap());
        let item = ItemId::new(game, Identifier::parse("hookshot").unwrap());

        assert_eq!(item.to_string(), "oot/hookshot");
    }
}
