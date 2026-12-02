//! Hints as the TypeScript side writes and reads them: values are plain
//! texts, typed here from the fields of their kind.

use crate::dto::{HintCatalogView, HintFieldName, HintKindChoices, NamedView};
use tracker_application::session::Session;
use tracker_domain::hint::{Hint, HintCatalog, HintField, HintValue};
use tracker_domain::id::{GameId, Identifier, ItemId};
use tracker_domain::tracker::Tracker;

/// The parts of a hint, as written by the editor or read from a save.
pub struct HintParts {
    pub game: String,
    pub kind: String,
    pub values: Vec<Option<String>>,
    pub note: String,
    pub done: bool,
}

/// The hint described by `parts`, typed with the game's hint kinds; `None`
/// when the game, the kind or a value is unknown.
pub fn hint_from_parts(tracker: &Tracker, parts: HintParts) -> Option<Hint> {
    let game: GameId = GameId::new(Identifier::parse(&parts.game).ok()?);
    let kind: Identifier = Identifier::parse(&parts.kind).ok()?;
    let catalog: &HintCatalog = tracker.hint_catalog(&game)?;
    let fields: &[HintField] = &catalog.kind(&kind)?.fields;
    let mut values: Vec<Option<HintValue>> = Vec::new();
    for (field, written) in fields
        .iter()
        .zip(parts.values.iter().chain(std::iter::repeat(&None)))
    {
        let value: Option<HintValue> = match written.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(text) => Some(match field {
                HintField::Zone | HintField::Goal | HintField::Location => {
                    HintValue::Entry(Identifier::parse(text).ok()?)
                }
                HintField::Item => HintValue::Item(ItemId::parse(text).ok()?),
                HintField::Text => HintValue::Text(text.to_string()),
            }),
        };
        values.push(value);
    }
    Some(Hint {
        game,
        kind,
        values,
        note: parts.note,
        done: parts.done,
    })
}

/// Everything the hint editor of a game offers.
pub fn catalog_view(session: &Session, game: &str) -> Option<HintCatalogView> {
    let game_id: GameId = GameId::new(Identifier::parse(game).ok()?);
    let catalog: &HintCatalog = session.tracker().hint_catalog(&game_id)?;
    let named = |entries: &[tracker_domain::hint::Named]| -> Vec<NamedView> {
        entries
            .iter()
            .map(|entry| NamedView {
                id: entry.id.to_string(),
                name: entry.name.clone(),
            })
            .collect()
    };
    let items: Vec<NamedView> = session
        .library()
        .games()
        .iter()
        .filter(|candidate| candidate.id == game_id)
        .flat_map(|candidate| &candidate.items)
        .map(|item| NamedView {
            id: item.id().to_string(),
            name: item.name().to_string(),
        })
        .collect();
    Some(HintCatalogView {
        kinds: catalog
            .kinds
            .iter()
            .map(|kind| HintKindChoices {
                id: kind.id.to_string(),
                name: kind.name.clone(),
                fields: kind.fields.iter().map(|field| field_name(*field)).collect(),
            })
            .collect(),
        zones: named(&catalog.zones),
        goals: named(&catalog.goals),
        locations: named(&catalog.locations),
        items,
    })
}

fn field_name(field: HintField) -> HintFieldName {
    match field {
        HintField::Zone => HintFieldName::Zone,
        HintField::Goal => HintFieldName::Goal,
        HintField::Location => HintFieldName::Location,
        HintField::Item => HintFieldName::Item,
        HintField::Text => HintFieldName::Text,
    }
}
