//! The state of a room: what every participant sees.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The zones of the window, by layout id (`pack/layout`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ArrangementData {
    Pane { layout: String },
    Split { row: bool, parts: Vec<PartData> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartData {
    pub share: u32,
    pub arrangement: ArrangementData,
}

/// The layouts on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositionData {
    pub arrangement: Option<ArrangementData>,
    pub hidden: Vec<String>,
}

/// The state of one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemData {
    pub progress: u32,
    pub marks: Vec<u32>,
}

/// A hint, its values written as ids or texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HintData {
    pub game: String,
    pub kind: String,
    pub values: Vec<Option<String>>,
    pub note: String,
    pub done: bool,
}

/// One change of a room. Values are absolute: applying a change twice is
/// the same as applying it once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// An item left its start state, or came back to it (`None`).
    Item {
        item: String,
        state: Option<ItemData>,
    },
    Note {
        note: String,
        text: String,
    },
    /// A line of a hint list, written or emptied (`None`).
    Hint {
        list: String,
        index: u32,
        hint: Option<HintData>,
    },
    Composition {
        composition: CompositionData,
    },
    /// Every item, note and hint back to the start; the layouts stay.
    Reset,
}

/// What a room holds. The server keeps it without understanding it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    pub composition: CompositionData,
    /// Only the items that left their start state.
    pub items: BTreeMap<String, ItemData>,
    /// Only the notes that are not empty.
    pub notes: BTreeMap<String, String>,
    /// Keyed by `list#index`.
    pub hints: BTreeMap<String, HintData>,
}

/// The key of a hint line in `RoomState::hints`.
pub fn hint_key(list: &str, index: u32) -> String {
    format!("{list}#{index}")
}

/// The list and index of a hint key.
pub fn hint_slot(key: &str) -> Option<(&str, u32)> {
    let (list, index) = key.rsplit_once('#')?;
    Some((list, index.parse().ok()?))
}

impl RoomState {
    pub fn empty() -> RoomState {
        RoomState {
            composition: CompositionData {
                arrangement: None,
                hidden: Vec::new(),
            },
            items: BTreeMap::new(),
            notes: BTreeMap::new(),
            hints: BTreeMap::new(),
        }
    }

    pub fn apply(&mut self, change: &Change) {
        match change {
            Change::Item { item, state } => match state {
                Some(state) => {
                    self.items.insert(item.clone(), state.clone());
                }
                None => {
                    self.items.remove(item);
                }
            },
            Change::Note { note, text } => {
                if text.is_empty() {
                    self.notes.remove(note);
                } else {
                    self.notes.insert(note.clone(), text.clone());
                }
            }
            Change::Hint { list, index, hint } => {
                let key: String = hint_key(list, *index);
                match hint {
                    Some(hint) => {
                        self.hints.insert(key, hint.clone());
                    }
                    None => {
                        self.hints.remove(&key);
                    }
                }
            }
            Change::Composition { composition } => self.composition = composition.clone(),
            Change::Reset => {
                self.items.clear();
                self.notes.clear();
                self.hints.clear();
            }
        }
    }

    /// Whether no item, note or hint is written.
    pub fn is_blank(&self) -> bool {
        self.items.is_empty() && self.notes.is_empty() && self.hints.is_empty()
    }

    /// The changes that turn `self` into `next`.
    pub fn changes_to(&self, next: &RoomState) -> Vec<Change> {
        let mut changes: Vec<Change> = Vec::new();
        if self.composition != next.composition {
            changes.push(Change::Composition {
                composition: next.composition.clone(),
            });
        }
        // Everything emptied at once is one reset, not one change per item.
        if next.is_blank() && !self.is_blank() {
            changes.push(Change::Reset);
            return changes;
        }
        for item in self.items.keys().chain(next.items.keys()) {
            let before: Option<&ItemData> = self.items.get(item);
            let after: Option<&ItemData> = next.items.get(item);
            let already: bool = changes
                .iter()
                .any(|change| matches!(change, Change::Item { item: known, .. } if known == item));
            if before != after && !already {
                changes.push(Change::Item {
                    item: item.clone(),
                    state: after.cloned(),
                });
            }
        }
        for note in self.notes.keys().chain(next.notes.keys()) {
            let before: Option<&String> = self.notes.get(note);
            let after: Option<&String> = next.notes.get(note);
            let already: bool = changes
                .iter()
                .any(|change| matches!(change, Change::Note { note: known, .. } if known == note));
            if before != after && !already {
                changes.push(Change::Note {
                    note: note.clone(),
                    text: after.cloned().unwrap_or_default(),
                });
            }
        }
        for key in self.hints.keys().chain(next.hints.keys()) {
            let Some((list, index)) = hint_slot(key) else {
                continue;
            };
            let before: Option<&HintData> = self.hints.get(key);
            let after: Option<&HintData> = next.hints.get(key);
            let already: bool = changes.iter().any(|change| {
                matches!(change, Change::Hint { list: known, index: at, .. } if known == list && *at == index)
            });
            if before != after && !already {
                changes.push(Change::Hint {
                    list: list.to_string(),
                    index,
                    hint: after.cloned(),
                });
            }
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(progress: u32) -> ItemData {
        ItemData {
            progress,
            marks: Vec::new(),
        }
    }

    #[test]
    fn applying_a_change_twice_changes_nothing_more() {
        let mut state = RoomState::empty();
        let change = Change::Item {
            item: "oot/bow".to_string(),
            state: Some(item(1)),
        };

        state.apply(&change);
        let once = state.clone();
        state.apply(&change);

        assert_eq!(state, once);
    }

    #[test]
    fn the_changes_between_two_states_rebuild_the_second() {
        let mut before = RoomState::empty();
        before.apply(&Change::Item {
            item: "oot/bow".to_string(),
            state: Some(item(1)),
        });
        before.apply(&Change::Note {
            note: "notes".to_string(),
            text: "old".to_string(),
        });
        let mut after = before.clone();
        after.apply(&Change::Item {
            item: "oot/bow".to_string(),
            state: None,
        });
        after.apply(&Change::Item {
            item: "oot/hookshot".to_string(),
            state: Some(item(2)),
        });
        after.apply(&Change::Note {
            note: "notes".to_string(),
            text: String::new(),
        });

        let changes = before.changes_to(&after);
        let mut rebuilt = before.clone();
        for change in &changes {
            rebuilt.apply(change);
        }

        assert_eq!(rebuilt, after);
        assert_eq!(changes.len(), 3);
    }

    #[test]
    fn emptying_everything_is_one_reset() {
        let mut before = RoomState::empty();
        for name in ["oot/bow", "oot/hookshot", "oot/hammer"] {
            before.apply(&Change::Item {
                item: name.to_string(),
                state: Some(item(1)),
            });
        }

        let changes = before.changes_to(&RoomState::empty());

        assert_eq!(changes, vec![Change::Reset]);
    }

    #[test]
    fn reset_keeps_the_layouts() {
        let mut state = RoomState::empty();
        state
            .composition
            .hidden
            .push("oot-standard/notes".to_string());
        state.apply(&Change::Item {
            item: "oot/bow".to_string(),
            state: Some(item(1)),
        });

        state.apply(&Change::Reset);

        assert!(state.items.is_empty());
        assert_eq!(state.composition.hidden.len(), 1);
    }

    #[test]
    fn hint_keys_read_back() {
        assert_eq!(hint_slot(&hint_key("woth", 3)), Some(("woth", 3)));
    }
}
