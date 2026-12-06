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
            Some(text) => Some(typed_value(tracker, catalog, *field, text)),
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

/// The entry of the field's list whose id is `text`, or `text` itself as
/// free text: the lists help, they do not forbid.
fn typed_value(
    tracker: &Tracker,
    catalog: &HintCatalog,
    field: HintField,
    text: &str,
) -> HintValue {
    let free = || HintValue::Text(text.to_string());
    match field {
        HintField::Zone | HintField::Goal | HintField::Location => Identifier::parse(text)
            .ok()
            .filter(|id| catalog.choices(field).iter().any(|named| &named.id == id))
            .map_or_else(free, HintValue::Entry),
        HintField::Item => ItemId::parse(text)
            .ok()
            .filter(|item| tracker.definition(item).is_some())
            .map_or_else(free, HintValue::Item),
        HintField::Text => free(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library_of;
    use std::path::Path;
    use tracker_domain::composition::Composition;
    use tracker_pack::disk::read_folder;
    use tracker_pack::pack::read_pack;

    fn session() -> Session {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/oot");
        let pack = read_pack(&read_folder(&folder).unwrap()).pack.unwrap();
        let mut composition = Composition::empty();
        composition.add(pack.layouts[0].id.clone());
        Session::open(library_of(&[pack]).unwrap(), composition).unwrap()
    }

    fn woth(value: &str) -> Option<Hint> {
        hint_from_parts(
            session().tracker(),
            HintParts {
                game: "oot".to_string(),
                kind: "woth".to_string(),
                values: vec![Some(value.to_string())],
                note: String::new(),
                done: false,
            },
        )
    }

    #[test]
    fn a_known_id_is_an_entry_of_the_list() {
        let hint = woth("deku-tree").unwrap();

        assert_eq!(
            hint.values,
            vec![Some(HintValue::Entry(
                Identifier::parse("deku-tree").unwrap()
            ))]
        );
    }

    #[test]
    fn anything_else_is_kept_as_free_text() {
        let hint = woth("Lost Woods bridge").unwrap();

        assert_eq!(
            hint.values,
            vec![Some(HintValue::Text("Lost Woods bridge".to_string()))]
        );
    }
}
