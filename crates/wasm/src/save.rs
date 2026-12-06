//! Converts a session to its saved form and back (docs/06-architecture.md §7).

use crate::dto::{ArrangementSave, HintSave, ItemSave, NoteSave, PartSave, SessionSave};
use crate::hints::{HintParts, hint_from_parts};
use tracker_application::session::Session;
use tracker_application::zoom::Zoom;
use tracker_domain::composition::{Arrangement, Composition, Direction, Split};
use tracker_domain::hint::{Hint, HintSlot, HintValue};
use tracker_domain::id::{Identifier, ItemId, LayoutId};
use tracker_domain::item::ItemState;
use tracker_domain::tracker::Tracker;

/// The version of the save format; increase it when the format changes.
/// 2: splits lost their shares, and the zoom is saved. Version 1 is still read.
pub const SAVE_VERSION: u32 = 2;

pub fn save(session: &Session) -> SessionSave {
    let composition: &Composition = session.composition();
    SessionSave {
        version: SAVE_VERSION,
        arrangement: composition.arrangement().map(save_arrangement),
        hidden: composition
            .layouts()
            .into_iter()
            .filter(|layout| composition.is_hidden(layout))
            .map(ToString::to_string)
            .collect(),
        items: session
            .tracker()
            .changed_states()
            .map(|(item, state)| ItemSave {
                item: item.to_string(),
                progress: state.progress,
                marks: state.marks.clone(),
            })
            .collect(),
        notes: session
            .tracker()
            .notes()
            .map(|(note, text)| NoteSave {
                note: note.to_string(),
                text: text.to_string(),
            })
            .collect(),
        hints: session
            .tracker()
            .hints()
            .map(|(slot, hint)| HintSave {
                list: slot.list.to_string(),
                index: slot.index,
                game: hint.game.to_string(),
                kind: hint.kind.to_string(),
                values: hint
                    .values
                    .iter()
                    .map(|value| {
                        value.as_ref().map(|written| match written {
                            HintValue::Entry(entry) => entry.to_string(),
                            HintValue::Item(item) => item.to_string(),
                            HintValue::Text(text) => text.clone(),
                        })
                    })
                    .collect(),
                note: hint.note.clone(),
                done: hint.done,
            })
            .collect(),
        zoom: Some(session.zoom().percent()),
    }
}

/// The zoom of a save; x1 when absent or unknown.
pub fn zoom(save: &SessionSave) -> Zoom {
    save.zoom
        .and_then(Zoom::from_percent)
        .unwrap_or(Zoom::Normal)
}

fn save_arrangement(arrangement: &Arrangement) -> ArrangementSave {
    match arrangement {
        Arrangement::Pane(layout) => ArrangementSave::Pane {
            layout: layout.to_string(),
        },
        Arrangement::Split(split) => ArrangementSave::Split {
            row: split.direction == Direction::Row,
            parts: split
                .parts
                .iter()
                .map(|part| PartSave {
                    arrangement: save_arrangement(part),
                })
                .collect(),
        },
    }
}

/// The composition of a save; layouts with invalid names are skipped.
pub fn composition(save: &SessionSave) -> Option<Composition> {
    let arrangement: Arrangement = save.arrangement.as_ref().and_then(restore_arrangement)?;
    let mut composition: Composition = Composition::arranged(arrangement);
    for hidden in &save.hidden {
        if let Ok(layout) = LayoutId::parse(hidden) {
            composition.hide(&layout);
        }
    }
    Some(composition)
}

fn restore_arrangement(saved: &ArrangementSave) -> Option<Arrangement> {
    match saved {
        ArrangementSave::Pane { layout } => LayoutId::parse(layout).ok().map(Arrangement::Pane),
        ArrangementSave::Split { row, parts } => {
            let parts: Vec<Arrangement> = parts
                .iter()
                .filter_map(|part| restore_arrangement(&part.arrangement))
                .collect();
            Some(Arrangement::Split(Split {
                direction: if *row {
                    Direction::Row
                } else {
                    Direction::Column
                },
                parts,
            }))
        }
    }
}

/// The item states and notes of a save.
pub struct SavedStates {
    pub items: Vec<(ItemId, ItemState)>,
    pub notes: Vec<(Identifier, String)>,
    pub hints: Vec<(HintSlot, Hint)>,
}

/// The item states and notes of a save; invalid names are skipped.
pub fn states(save: &SessionSave, tracker: &Tracker) -> SavedStates {
    let items: Vec<(ItemId, ItemState)> = save
        .items
        .iter()
        .filter_map(|saved| {
            ItemId::parse(&saved.item).ok().map(|item| {
                (
                    item,
                    ItemState {
                        progress: saved.progress,
                        marks: saved.marks.clone(),
                    },
                )
            })
        })
        .collect();
    let notes: Vec<(Identifier, String)> = save
        .notes
        .iter()
        .filter_map(|saved| {
            Identifier::parse(&saved.note)
                .ok()
                .map(|note| (note, saved.text.clone()))
        })
        .collect();
    let hints: Vec<(HintSlot, Hint)> = save
        .hints
        .iter()
        .filter_map(|saved| {
            let list: Identifier = Identifier::parse(&saved.list).ok()?;
            let hint: Hint = hint_from_parts(
                tracker,
                HintParts {
                    game: saved.game.clone(),
                    kind: saved.kind.clone(),
                    values: saved.values.clone(),
                    note: saved.note.clone(),
                    done: saved.done,
                },
            )?;
            Some((
                HintSlot {
                    list,
                    index: saved.index,
                },
                hint,
            ))
        })
        .collect();
    SavedStates {
        items,
        notes,
        hints,
    }
}
