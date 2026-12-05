//! Hints (docs/04-modele-domaine.md §5): what the gossip stones said.
//!
//! A game declares its hint kinds and the lists their fields pick from:
//! zones, goals and hintable locations. A layout shows hint lists; each line
//! of a list holds one hint.

use crate::id::{GameId, Identifier, ItemId};
use std::fmt;

/// A named entry of a game list, such as the zone `deku-tree` "Deku Tree".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: Identifier,
    pub name: String,
}

/// What a field of a hint holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintField {
    /// A zone of the game, such as Deku Tree.
    Zone,
    /// A goal of "path" hints, such as Volvagia.
    Goal,
    /// A hintable location, such as Frogs 2.
    Location,
    /// An item of the game.
    Item,
    /// Free text.
    Text,
}

/// A kind of hint, such as Way of the Hero, and the fields it asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintKind {
    pub id: Identifier,
    pub name: String,
    pub fields: Vec<HintField>,
}

/// The hint kinds of a game and the lists their fields pick from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintCatalog {
    pub kinds: Vec<HintKind>,
    pub zones: Vec<Named>,
    pub goals: Vec<Named>,
    pub locations: Vec<Named>,
}

impl HintCatalog {
    pub fn empty() -> HintCatalog {
        HintCatalog {
            kinds: Vec::new(),
            zones: Vec::new(),
            goals: Vec::new(),
            locations: Vec::new(),
        }
    }

    pub fn kind(&self, id: &Identifier) -> Option<&HintKind> {
        self.kinds.iter().find(|kind| &kind.id == id)
    }

    /// The entries a field picks from; free text and items have none here.
    pub fn choices(&self, field: HintField) -> &[Named] {
        match field {
            HintField::Zone => &self.zones,
            HintField::Goal => &self.goals,
            HintField::Location => &self.locations,
            HintField::Item | HintField::Text => &[],
        }
    }
}

/// The value written in one field of a hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintValue {
    /// An entry of a game list: a zone, a goal or a location.
    Entry(Identifier),
    Item(ItemId),
    Text(String),
}

/// A hint written by the player (docs/04-modele-domaine.md §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The game whose hint kinds and lists the hint uses.
    pub game: GameId,
    pub kind: Identifier,
    /// One value per field of the kind; `None` while not filled.
    pub values: Vec<Option<HintValue>>,
    /// Free text, always possible next to the fields.
    pub note: String,
    /// The zone was explored, the hint dealt with.
    pub done: bool,
}

/// Where a hint is kept: line `index` of the hint list `list`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HintSlot {
    pub list: Identifier,
    pub index: u32,
}

impl fmt::Display for HintSlot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#{}", self.list, self.index)
    }
}

/// Why a hint does not fit its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintError {
    UnknownKind(Identifier),
    WrongFieldCount {
        expected: usize,
        found: usize,
    },
    /// The value of field number `field` does not fit it.
    InvalidValue {
        field: usize,
    },
}

impl fmt::Display for HintError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HintError::UnknownKind(kind) => write!(formatter, "unknown hint kind {kind}"),
            HintError::WrongFieldCount { expected, found } => write!(
                formatter,
                "this hint kind has {expected} fields, not {found}"
            ),
            HintError::InvalidValue { field } => {
                write!(formatter, "field {} does not fit this hint kind", field + 1)
            }
        }
    }
}

impl Hint {
    /// Checks the hint against its kind in `catalog`; `item_exists` says
    /// whether an item is defined.
    pub fn check(
        &self,
        catalog: &HintCatalog,
        item_exists: &dyn Fn(&ItemId) -> bool,
    ) -> Result<(), HintError> {
        let kind: &HintKind = catalog
            .kind(&self.kind)
            .ok_or_else(|| HintError::UnknownKind(self.kind.clone()))?;
        if kind.fields.len() != self.values.len() {
            return Err(HintError::WrongFieldCount {
                expected: kind.fields.len(),
                found: self.values.len(),
            });
        }
        for (index, (field, value)) in kind.fields.iter().zip(&self.values).enumerate() {
            let fits: bool = match (field, value) {
                (_, None) => true,
                (HintField::Item, Some(HintValue::Item(item))) => item_exists(item),
                // Free text fits every field: the lists help, they do not
                // forbid (docs/04-modele-domaine.md §5.2).
                (_, Some(HintValue::Text(_))) => true,
                (
                    HintField::Zone | HintField::Goal | HintField::Location,
                    Some(HintValue::Entry(entry)),
                ) => catalog
                    .choices(*field)
                    .iter()
                    .any(|named| &named.id == entry),
                (_, Some(_)) => false,
            };
            if !fits {
                return Err(HintError::InvalidValue { field: index });
            }
        }
        Ok(())
    }

    /// Whether nothing is written in it.
    pub fn is_blank(&self) -> bool {
        self.values.iter().all(Option::is_none) && self.note.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identifier(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    fn catalog() -> HintCatalog {
        HintCatalog {
            kinds: vec![
                HintKind {
                    id: identifier("woth"),
                    name: "Way of the Hero".to_string(),
                    fields: vec![HintField::Zone],
                },
                HintKind {
                    id: identifier("sometimes"),
                    name: "Sometimes".to_string(),
                    fields: vec![HintField::Location, HintField::Item],
                },
            ],
            zones: vec![Named {
                id: identifier("deku-tree"),
                name: "Deku Tree".to_string(),
            }],
            goals: Vec::new(),
            locations: vec![Named {
                id: identifier("frogs-2"),
                name: "Frogs 2".to_string(),
            }],
        }
    }

    fn bow() -> ItemId {
        ItemId::new(GameId::new(identifier("oot")), identifier("bow"))
    }

    #[test]
    fn a_hint_with_known_values_is_accepted() {
        let hint = Hint {
            game: GameId::new(identifier("oot")),
            kind: identifier("sometimes"),
            values: vec![
                Some(HintValue::Entry(identifier("frogs-2"))),
                Some(HintValue::Item(bow())),
            ],
            note: String::new(),
            done: false,
        };

        assert_eq!(hint.check(&catalog(), &|item| item == &bow()), Ok(()));
    }

    #[test]
    fn a_value_from_the_wrong_list_is_refused() {
        let hint = Hint {
            game: GameId::new(identifier("oot")),
            kind: identifier("woth"),
            values: vec![Some(HintValue::Entry(identifier("frogs-2")))],
            note: String::new(),
            done: false,
        };

        assert_eq!(
            hint.check(&catalog(), &|_| true),
            Err(HintError::InvalidValue { field: 0 })
        );
    }

    #[test]
    fn free_text_fits_a_list_field() {
        let hint = Hint {
            game: GameId::new(identifier("oot")),
            kind: identifier("woth"),
            values: vec![Some(HintValue::Text("Lost Woods bridge".to_string()))],
            note: String::new(),
            done: false,
        };

        assert_eq!(hint.check(&catalog(), &|_| true), Ok(()));
    }

    #[test]
    fn fields_may_stay_empty_while_writing() {
        let hint = Hint {
            game: GameId::new(identifier("oot")),
            kind: identifier("sometimes"),
            values: vec![Some(HintValue::Entry(identifier("frogs-2"))), None],
            note: String::new(),
            done: false,
        };

        assert_eq!(hint.check(&catalog(), &|_| true), Ok(()));
        assert!(!hint.is_blank());
    }

    #[test]
    fn an_unknown_kind_is_refused() {
        let hint = Hint {
            game: GameId::new(identifier("oot")),
            kind: identifier("foolish"),
            values: Vec::new(),
            note: String::new(),
            done: false,
        };

        assert_eq!(
            hint.check(&catalog(), &|_| true),
            Err(HintError::UnknownKind(identifier("foolish")))
        );
    }
}
