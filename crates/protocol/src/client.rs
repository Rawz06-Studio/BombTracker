//! The client side of a room: changes show at once, and the server's order
//! wins (docs/06-architecture.md §6.1).
//!
//! A local change is applied right away and sent. Until the server has sent
//! back every change this client made to a key (an item, a note…), updates
//! from others on that key are skipped: one of ours is still on its way and
//! the server will settle on the last one.

use crate::state::Change;
use std::collections::BTreeMap;

/// What a change is about; two changes with the same key replace each other.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKey {
    Item(String),
    Note(String),
    Hint(String, u32),
    Composition,
    Reset,
}

pub fn key_of(change: &Change) -> ChangeKey {
    match change {
        Change::Item { item, .. } => ChangeKey::Item(item.clone()),
        Change::Note { note, .. } => ChangeKey::Note(note.clone()),
        Change::Hint { list, index, .. } => ChangeKey::Hint(list.clone(), *index),
        Change::Composition { .. } => ChangeKey::Composition,
        Change::Reset => ChangeKey::Reset,
    }
}

/// What to do with an update from the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// Apply the change to the local state.
    Apply,
    /// Skip it: a change of ours on the same key is still on its way, or it
    /// is an echo of ours that a later one of ours replaces.
    Skip,
}

/// The sync bookkeeping of a joined room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncClient {
    connection: Option<u64>,
    revision: u64,
    pending: BTreeMap<ChangeKey, u32>,
}

impl SyncClient {
    pub fn new() -> SyncClient {
        SyncClient {
            connection: None,
            revision: 0,
            pending: BTreeMap::new(),
        }
    }

    pub fn connection(&self) -> Option<u64> {
        self.connection
    }

    pub fn welcomed(&mut self, connection: u64) {
        self.connection = Some(connection);
        self.pending.clear();
    }

    /// A snapshot replaces everything: nothing of ours is pending any more.
    pub fn snapshot(&mut self, revision: u64) {
        self.revision = revision;
        self.pending.clear();
    }

    /// A change of ours, about to be sent.
    pub fn sent(&mut self, change: &Change) {
        *self.pending.entry(key_of(change)).or_insert(0) += 1;
    }

    /// The connection dropped: no echo will come back.
    pub fn disconnected(&mut self) {
        self.connection = None;
        self.pending.clear();
    }

    pub fn update(&mut self, change: &Change, revision: u64, origin: u64) -> UpdateOutcome {
        if revision <= self.revision {
            return UpdateOutcome::Skip;
        }
        self.revision = revision;
        let key: ChangeKey = key_of(change);
        if Some(origin) == self.connection {
            let left: u32 = match self.pending.get_mut(&key) {
                Some(count) => {
                    *count = count.saturating_sub(1);
                    *count
                }
                None => 0,
            };
            if left == 0 {
                self.pending.remove(&key);
                // Our last change on this key: the server's value, which is
                // ours, is already shown.
            }
            return UpdateOutcome::Skip;
        }
        if self.pending.contains_key(&key) {
            UpdateOutcome::Skip
        } else {
            UpdateOutcome::Apply
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ItemData;

    fn bow(progress: u32) -> Change {
        Change::Item {
            item: "oot/bow".to_string(),
            state: Some(ItemData {
                progress,
                marks: Vec::new(),
            }),
        }
    }

    #[test]
    fn updates_from_others_apply() {
        let mut client = SyncClient::new();
        client.welcomed(1);

        assert_eq!(client.update(&bow(1), 1, 2), UpdateOutcome::Apply);
    }

    #[test]
    fn others_are_skipped_while_our_change_is_on_its_way() {
        let mut client = SyncClient::new();
        client.welcomed(1);
        client.sent(&bow(1));

        let theirs = client.update(&bow(0), 1, 2);
        let our_echo = client.update(&bow(1), 2, 1);
        let later = client.update(&bow(0), 3, 2);

        assert_eq!(theirs, UpdateOutcome::Skip);
        assert_eq!(our_echo, UpdateOutcome::Skip);
        assert_eq!(later, UpdateOutcome::Apply);
    }

    #[test]
    fn old_revisions_are_skipped() {
        let mut client = SyncClient::new();
        client.welcomed(1);
        client.snapshot(5);

        assert_eq!(client.update(&bow(1), 4, 2), UpdateOutcome::Skip);
    }
}
